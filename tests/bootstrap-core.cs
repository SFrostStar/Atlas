using System;
using System.Collections.Generic;
using System.Net;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;

[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.6.2")]

internal class SelfTest
{
    static readonly string[] Required =
    {
        "Atlas Launcher.exe", "resources/app.asar", "atlas-portable.json", "bundle/game/atlas-client.exe",
        "bundle/game/atlas-ctl.exe", "bundle/game/atlas-prepare.exe", "bundle/game/libc++.dll",
        "bundle/game/libunwind.dll", "bundle/game/libwinpthread-1.dll", "bundle/game/atlas-runtime.json",
        "bundle/game/game-root/research-lock.json", "bundle/game/game-root/exporters/manifest.json"
    };

    static void Equal(object actual, object expected)
    {
        if (!object.Equals(actual, expected)) throw new Exception("Expected " + expected + ", got " + actual);
    }

    static void Rejects<T>(Action action) where T : Exception
    {
        try { action(); }
        catch (T) { return; }
        throw new Exception("Expected " + typeof(T).Name);
    }

    static string Hash(byte[] data)
    {
        using (var sha = SHA256.Create())
            return BitConverter.ToString(sha.ComputeHash(data)).Replace("-", "").ToLowerInvariant();
    }

    static byte[] Json(object value) { return Encoding.UTF8.GetBytes(new JavaScriptSerializer().Serialize(value)); }

    static UpdateCore.Update Package(string root, Version version, out string archive, bool unexpected = false, bool symlink = false)
    {
        var text = version.ToString();
        archive = Path.Combine(root, "Atlas-" + text + "-Update.zip");
        var data = Encoding.ASCII.GetBytes("payload-" + text);
        var files = Required.Select(path => new { path = path, size = data.Length, sha256 = Hash(data) }).ToArray();
        using (var stream = File.Create(archive))
        using (var zip = new ZipArchive(stream, ZipArchiveMode.Create))
        {
            foreach (var file in files)
            {
                var entry = zip.CreateEntry(file.path);
                if (symlink && file.path == Required[0]) entry.ExternalAttributes = unchecked((int)0xA1FF0000);
                using (var output = entry.Open()) output.Write(data, 0, data.Length);
            }
            if (unexpected) zip.CreateEntry("../escape.txt");
        }
        var sha=Hash(File.ReadAllBytes(archive));
        var tag="atlas-payload-"+text;
        var name="Atlas-"+text+"-Update.zip";
        var size=new FileInfo(archive).Length;
        var url=new Uri("https://github.com/SFrostStar/Atlas/releases/download/"+tag+"/"+name);
        var manifest=Json(new { schema=1, repository="SFrostStar/Atlas", platform="win32-x64",version=text,tag=tag,
                                archive=new {name=name,size=size,sha256=sha},files=files});
        var manifestName="atlas-update.json";
        var manifestUri="https://github.com/SFrostStar/Atlas/releases/download/"+tag+"/"+manifestName;
        var latestBytes=Json(new { tag_name="atlas-"+text,draft=false,prerelease=false,
            assets=new[] {new {name="Atlas-Launcher.exe",state="uploaded"}}});
        var payloadBytes=Json(new { tag_name=tag,draft=false,prerelease=true,assets=new[] {
             new {name=manifestName,size=(long)manifest.Length,digest="sha256:"+Hash(manifest),state="uploaded",browser_download_url=manifestUri},
             new {name=name,size=size,digest="sha256:"+sha,state="uploaded",browser_download_url=url.AbsoluteUri}
        }});
        int calls=0, callbacks=0;
        var update=UpdateCore.FindUpdate(null, (uri,token)=>{
             calls++;
             switch(calls)
             {
               case 1: Equal(uri.AbsolutePath,"/repos/SFrostStar/Atlas/releases/latest"); return latestBytes;
               case 2: Equal(callbacks,1); Equal(uri.AbsolutePath,"/repos/SFrostStar/Atlas/releases/tags/"+tag); return payloadBytes;
               default: Equal(uri.AbsoluteUri,manifestUri); return manifest;
             }
        }, CancellationToken.None, discovered=>{Equal(discovered,version);callbacks++;});
        Equal(calls,3);
        calls=0;
        Equal(UpdateCore.FindUpdate(version,(uri,token)=>{calls++;return latestBytes;},CancellationToken.None),null);
        Equal(calls,1);
        return update;
    }

    static UpdateCore.Update RangedPackage(Version version, out byte[] bytes)
    {
        var files = new List<UpdateCore.PackageFile>();
        using (var stream = new MemoryStream())
        {
            using (var zip = new ZipArchive(stream, ZipArchiveMode.Create, true))
            {
                foreach (var path in Required)
                {
                    var contents = Encoding.ASCII.GetBytes(new string('x', 4096) +
                        (path == "bundle/game/atlas-client.exe" ? version.ToString() : path));
                    var header = (int)stream.Position;
                    using (var output = zip.CreateEntry(path).Open()) output.Write(contents, 0, contents.Length);
                    var zipBytes = stream.GetBuffer();
                    Equal(BitConverter.ToUInt32(zipBytes, header), 0x04034b50u);
                    files.Add(new UpdateCore.PackageFile {
                        path = path, size = contents.Length, sha256 = Hash(contents),
                        zip = new UpdateCore.ZipRange {
                            offset = header + 30 + BitConverter.ToUInt16(zipBytes, header + 26) +
                                BitConverter.ToUInt16(zipBytes, header + 28),
                            size = BitConverter.ToUInt32(zipBytes, header + 18),
                            method = BitConverter.ToUInt16(zipBytes, header + 8)
                        }
                    });
                }
            }
            bytes = stream.ToArray();
        }
        var name = "Atlas-" + version + "-Update.zip";
        var tag = "atlas-payload-" + version;
        var hash = Hash(bytes);
        var uri = new Uri("https://github.com/SFrostStar/Atlas/releases/download/" + tag + "/" + name);
        var manifest = Json(new { schema = 1, repository = "SFrostStar/Atlas", platform = "win32-x64",
            version = version.ToString(), tag = tag, files = files,
            archive = new { name = name, size = bytes.Length, sha256 = hash } });
        return UpdateCore.ParseManifest(manifest, version, tag, uri, bytes.Length, hash);
    }

    static void TestIncremental(string root)
    {
        var requests = new List<UpdateCore.ZipRange>();
        byte[] archive;
        var initial = RangedPackage(new Version("1.4.2"), out archive);
        Action<UpdateCore.ZipRange, Action<Stream>> fetch = (range, read) =>
        {
            requests.Add(range);
            using (var input = range == null ? new MemoryStream(archive) :
                new MemoryStream(archive, (int)range.offset, (int)range.size, false))
                read(input);
        };
        Equal(UpdateCore.InstallDownload(root, initial, null, CancellationToken.None, fetch), initial.Version);
        Equal(requests.Count, 1);
        Equal(requests[0], null);
        var installed = Path.GetDirectoryName(UpdateCore.LauncherPath(root, initial.Version));
        var damaged = Path.Combine(installed, "resources", "app.asar");
        var wrong = File.ReadAllBytes(damaged);
        wrong[0] ^= 1;
        File.WriteAllBytes(damaged, wrong);
        File.Delete(Path.Combine(installed, "bundle", "game", "libunwind.dll"));
        File.WriteAllText(Path.Combine(installed, "locales-extra.pak"), "obsolete");

        requests.Clear();
        var update = RangedPackage(new Version("1.4.4"), out archive);
        long received = -1, total = -1;
        Equal(UpdateCore.InstallDownload(root, update, (done, size) => { received = done; total = size; },
            CancellationToken.None, fetch), update.Version);
        var expected = new[] { "bundle/game/atlas-client.exe", "resources/app.asar", "bundle/game/libunwind.dll" };
        Equal(requests.Count, expected.Length);
        foreach (var path in expected) Equal(requests.Contains(update.Files[path].zip), true);
        Equal(received, requests.Sum(range => range.size));
        Equal(total < update.Size, true);
        var folder = Path.GetDirectoryName(UpdateCore.LauncherPath(root, update.Version));
        Equal(File.Exists(Path.Combine(folder, "locales-extra.pak")), false);
        foreach (var file in update.Files.Values)
            Equal(Hash(File.ReadAllBytes(Path.Combine(folder, file.path))), file.sha256);

        requests.Clear();
        var next = RangedPackage(new Version("1.4.5"), out archive);
        using (var cancellation = new CancellationTokenSource())
        {
            Rejects<OperationCanceledException>(() => UpdateCore.InstallDownload(root, next, null, cancellation.Token,
                (range, read) => { cancellation.Cancel(); fetch(range, read); }));
        }
        Equal(UpdateCore.ReadInstalledVersion(root), update.Version);
        Equal(Directory.GetDirectories(Path.Combine(root, "versions"), ".staging-*").Length, 0);

        requests.Clear();
        Equal(UpdateCore.InstallDownload(root, next, null, CancellationToken.None, (range, read) =>
        {
            if (range != null)
            {
                requests.Add(range);
                throw new WebException("Test CDN ignored Range");
            }
            fetch(null, read);
        }), next.Version);
        Equal(requests.Count, 2);
        Equal(requests[0], next.Files["bundle/game/atlas-client.exe"].zip);
        Equal(requests[1], null);
        Equal(Directory.GetDirectories(Path.Combine(root, "versions"), ".staging-*").Length, 0);
        Console.WriteLine("Incremental bootstrap transferred only " + total + " of " + update.Size +
            " bytes when the game file changed and two files needed repair.");
    }

    [STAThread]
    static void Main(string[] args)
    {
        var work=args[0];
        TestIncremental(Path.Combine(work, "ranged"));
        var root=Path.Combine(work,"inst");
        Directory.CreateDirectory(Path.Combine(root,"data"));
        Directory.CreateDirectory(Path.Combine(root,"runtime"));
        File.WriteAllText(Path.Combine(root,"data","world"),"keep");
        File.WriteAllText(Path.Combine(root,"runtime","files"),"keep");
        string first,second,invalid,linked,corrupt,cancelled;
        var v1=new Version("1.3.0");
        var v2=new Version("1.3.1");
        var v3=new Version("1.3.2");
        var v4=new Version("1.3.3");
        var p1=Package(work,v1,out first);
        var p2=Package(work,v2,out second);
        var p3=Package(work,v3,out invalid,true);
        var p4=Package(work,v4,out linked,false,true);
        var corrupted = Package(work, new Version("1.3.4"), out corrupt);
        var cancelledUpdate = Package(work, new Version("1.3.5"), out cancelled);
        var corruptBytes = File.ReadAllBytes(corrupt);
        corruptBytes[0] ^= 1;
        File.WriteAllBytes(corrupt, corruptBytes);

        var marker = Path.Combine(root, "atlas-bootstrap-version.txt");
        Equal(UpdateCore.ReadInstalledVersion(root),null);
        Equal(UpdateCore.InstallArchive(root,p1,first,CancellationToken.None),v1);
        Equal(UpdateCore.ReadInstalledVersion(root),v1);
        Equal(UpdateCore.InstallArchive(root,p2,second,CancellationToken.None),v2);
        Equal(UpdateCore.ReadInstalledVersion(root),v2);
        Equal(UpdateCore.InstallArchive(root,p1,first,CancellationToken.None),v2);
        Equal(File.ReadAllText(UpdateCore.LauncherPath(root, v1)), "payload-1.3.0");

        var activeMarker = File.ReadAllText(marker);
        Rejects<InvalidDataException>(() => UpdateCore.InstallArchive(root, p3, invalid, CancellationToken.None));
        Rejects<InvalidDataException>(() => UpdateCore.InstallArchive(root, p4, linked, CancellationToken.None));
        Rejects<InvalidDataException>(() => UpdateCore.InstallArchive(root, corrupted, corrupt, CancellationToken.None));
        Rejects<OperationCanceledException>(() => UpdateCore.InstallArchive(root, cancelledUpdate, cancelled, new CancellationToken(true)));
        Rejects<IOException>(() => UpdateCore.GuardPath(root, Path.Combine(work, "outside")));
        Equal(File.ReadAllText(marker), activeMarker);
        Equal(UpdateCore.ReadInstalledVersion(root), v2);

        Equal(Directory.GetDirectories(Path.Combine(root,"versions"),".staging-*").Length,0);
        Equal(File.ReadAllText(Path.Combine(root,"data","world")),"keep");
        Equal(File.ReadAllText(Path.Combine(root,"runtime","files")),"keep");
        Equal(File.ReadAllText(UpdateCore.LauncherPath(root,v2)),"payload-1.3.1");
        Equal(File.Exists(Path.Combine(root,"escape.txt")),false);

        var desktop = Path.Combine(work, "desktop");
        Directory.CreateDirectory(desktop);
        var sourceExe = Assembly.GetExecutingAssembly().Location;
        var loader = Path.Combine(root, DesktopEntry.LoaderName);
        var shortcut = Path.Combine(desktop, "Atlas.lnk");
        Equal(DesktopEntry.Install(root, desktop, sourceExe), shortcut);
        Equal(File.ReadAllBytes(loader).SequenceEqual(File.ReadAllBytes(sourceExe)), true);
        Equal(DesktopEntry.Install(root, desktop, loader), shortcut);
        var otherRoot = Path.Combine(work, "other-install");
        Directory.CreateDirectory(otherRoot);
        Equal(DesktopEntry.Install(otherRoot, desktop, sourceExe), Path.Combine(desktop, "Atlas Launcher.lnk"));
        Equal(DesktopEntry.Install(root, desktop, loader), shortcut);
        Console.WriteLine("Bootstrap core passed release checks, installation, upgrades, rollback, data preservation and desktop shortcuts.");
    }
}
