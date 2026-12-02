const fs = require('node:fs');
const path = require('node:path');
const INDEX_URL = 'https://horizon-rust.github.io/horizon-mods/index.json';
const PORTS = Object.freeze([
  {"id":"atlas-appleskin","name":"AppleSkin","icon":"apple","description":"Насыщение над шкалой голода, прогноз еды и здоровья, подсказки еды.","descriptionEn":"Saturation over the hunger bar, food and health preview, food tooltips.","scope":"AppleSkin 3.0.10 для Minecraft 26.3. Настройки: config/appleskin.json5.","scopeEn":"AppleSkin 3.0.10 for Minecraft 26.3. Settings: config/appleskin.json5.","version":"3.0.10","config":"config/appleskin.json5"},
  {"id":"atlas-armorindicator","name":"ArmorIndicator","icon":"shield","description":"Броня цели под прицелом, показатели прочности и цвет повреждённой экипировки.","descriptionEn":"Target armor HUD, durability figures and damaged-equipment tint.","scope":"Версия 1.0.0. Настройки: config/armorindicator.json.","scopeEn":"Version 1.0.0. Settings: config/armorindicator.json.","version":"1.0.0","config":"config/armorindicator.json"},
  {"id":"atlas-autosprint","name":"AutoSprint","icon":"footprints","description":"Автоматический обычный спринт при движении вперёд.","descriptionEn":"Automatically request normal sprint while moving forward.","scope":"Эталон: AutoSprint-1.21.4-Fabric.jar; правила обычного спринта сохраняются.","scopeEn":"Reference: AutoSprint-1.21.4-Fabric.jar; ordinary sprint rules are preserved.","version":"Minecraft 1.21.4","config":null},
  {"id":"atlas-noshakehand","name":"NoShakeHand","icon":"hand","description":"Настраиваемое покачивание камеры, руки и карты.","descriptionEn":"Configurable camera sway, hand bobbing and map pitch.","scope":"Версия 1.0.0. Настройки: config/noshakehand.json.","scopeEn":"Version 1.0.0. Settings: config/noshakehand.json.","version":"1.0.0","config":"config/noshakehand.json"},
  {"id":"atlas-zoomify","name":"Zoomify","icon":"scan-search","description":"Плавный зум, приближение колёсиком, дополнительный зум и настройки чувствительности.","descriptionEn":"Smooth zoom, scroll zoom, secondary zoom and sensitivity settings.","scope":"Версия 2.15.2+1.21.5. Настройки: config/zoomify.json; клавиши — в Mods.","scopeEn":"Version 2.15.2+1.21.5. Settings: config/zoomify.json; key bindings in Mods.","version":"2.15.2+1.21.5","config":"config/zoomify.json"},
  {"id":"atlas-mentionsound","name":"MentionSound","icon":"bell","description":"Звук при упоминании ника или выбранных имён, с поддержкой своего звукового файла.","descriptionEn":"Mention notifications for your nickname or extra names, with a custom sound file.","scope":"Версия 1.0.0. Настройки и sound.wav: config/mentionsound/.","scopeEn":"Version 1.0.0. Settings and sound.wav: config/mentionsound/.","version":"1.0.0","config":"config/mentionsound/config.json"},
  {"id":"atlas-radarmod","name":"Radar","icon":"radar","description":"Игроки рядом: голова, здоровье, расстояние и направление.","descriptionEn":"Nearby players: heads, health, distance and direction.","scope":"Версия 1.0.0 (betternear). R или /radar — настройки; config/radarmod.json.","scopeEn":"Version 1.0.0 (betternear). R or /radar opens settings; config/radarmod.json.","version":"1.0.0","config":"config/radarmod.json"},
  {"id":"atlas-crystaloptimizer","name":"Crystal Optimizer","icon":"gem","description":"Мгновенное скрытие атакованного кристалла и сброс задержки его взаимодействия.","descriptionEn":"Immediately hide attacked crystals and clear their interaction delay.","scope":"Версия 1.0.0. Работает на стороне клиента; настроек нет.","scopeEn":"Version 1.0.0. Client-side behavior; no configuration file.","version":"1.0.0","config":null},
  {"id":"atlas-nofluid","name":"NoFluid","icon":"waves","description":"Настройки тумана воды, лавы и рыхлого снега, оверлеев и подводной видимости.","descriptionEn":"Water, lava and powder-snow fog, overlay and underwater-visibility controls.","scope":"Версия 1.0.0. H — переключение, /nofluid; config/nofluid.json.","scopeEn":"Version 1.0.0. H toggles, /nofluid; config/nofluid.json.","version":"1.0.0","config":"config/nofluid.json"},
  {"id":"atlas-pvpsurvived","name":"PvPSurvived","icon":"shield-check","description":"Надпись и звук после окончания боя по сообщениям и полосе босса сервера.","descriptionEn":"A message and sound when server chat or boss bars report combat ended.","scope":"Версия 1.0.0. /pvpsurvived test|reload|toggle; config/pvpsurvived.json.","scopeEn":"Version 1.0.0. /pvpsurvived test|reload|toggle; config/pvpsurvived.json.","version":"1.0.0","config":"config/pvpsurvived.json"},
  {"id":"atlas-totempops","name":"TotemPops","icon":"repeat","description":"Счётчик потраченных тотемов под ником с цветами, временем сброса и настройкой текста.","descriptionEn":"Colored totem-pop counters below names, with timeout and text settings.","scope":"Версия 1.0.0. Настройки: config/totempops/config.yml; перечитываются автоматически.","scopeEn":"Version 1.0.0. Settings: config/totempops/config.yml; reloads automatically.","version":"1.0.0","config":"config/totempops/config.yml"},
  {"id":"atlas-autocraft","name":"AutoCraft","icon":"hammer","description":"Кнопки крафта кристаллов, ока Эндера и стрел моментального урона.","descriptionEn":"Crafting buttons for crystals, eyes of ender and harming arrows.","scope":"Версия 1.0.0. Интерфейс появляется у верстака.","scopeEn":"Version 1.0.0. The interface appears at a crafting table.","version":"1.0.0","config":null},
  {"id":"atlas-dropall","name":"DropAll","icon":"package-open","description":"Кнопка выбрасывания предметов из инвентаря или открытого сундука.","descriptionEn":"Drop-all buttons for the inventory and open chest.","scope":"Внутренняя версия 1.0.0 из dropall-2.0.0.jar.","scopeEn":"Internal version 1.0.0 from dropall-2.0.0.jar.","version":"1.0.0","config":null},
  {"id":"atlas-middleclickpearl","name":"MiddleClickPearl","icon":"mouse-pointer","description":"Бросок жемчуга Эндера из панели быстрого доступа средней кнопкой мыши.","descriptionEn":"Throw an ender pearl from the hotbar with the middle mouse button.","scope":"Версия 1.0.0. Настроек нет.","scopeEn":"Version 1.0.0. No configuration file.","version":"1.0.0","config":null},
  {"id":"atlas-sortmod","name":"Chest Sorter","icon":"arrow-down-up","description":"Кнопка сортировки сундука с исходным порядком и задержкой кликов.","descriptionEn":"A chest sorting button with the original ordering and click schedule.","scope":"Внутренняя версия 1.0.0 из sortmod-3.0.0.jar.","scopeEn":"Internal version 1.0.0 from sortmod-3.0.0.jar.","version":"1.0.0","config":null},
  {"id":"atlas-streamermode","name":"StreamerMode","icon":"eye-off","description":"Скрывает пароль в командах авторизации и истории чата.","descriptionEn":"Mask passwords in authentication commands and chat history.","scope":"Версия 1.0.0. Настройки: config/streamermode.json.","scopeEn":"Version 1.0.0. Settings: config/streamermode.json.","version":"1.0.0","config":"config/streamermode.json"},
  {"id":"atlas-chunkanimator","name":"Chunk Animator","icon":"layers","description":"Пять направлений появления чанков и одиннадцать функций плавности.","descriptionEn":"Five chunk entrance modes and eleven easing functions.","scope":"Версия 1.0.0+1.21.4. Настройки: config/chunkanimator.json.","scopeEn":"Version 1.0.0+1.21.4. Settings: config/chunkanimator.json.","version":"1.0.0+1.21.4","config":"config/chunkanimator.json"},
  {"id":"atlas-gammautils","name":"Gamma Utils","icon":"sun","description":"Переключение яркости и плавный переход между выбранными уровнями гаммы.","descriptionEn":"Toggle brightness and smoothly transition between configured gamma levels.","scope":"Версия 2.2.6 для Minecraft 1.21.5. Настройки: config/gammautils.json.","scopeEn":"Version 2.2.6 for Minecraft 1.21.5. Settings: config/gammautils.json.","version":"2.2.6","config":"config/gammautils.json"},
  {"id":"atlas-aspectratio","name":"Aspect Ratio","icon":"monitor","description":"Изменение соотношения сторон в игре. Меню открывается клавишей H.","descriptionEn":"Adjust the in-game aspect ratio. Press H for the slider and presets.","scope":"Версия 1.0.0. Ползунок и пресеты применяются сразу.","scopeEn":"Version 1.0.0. Slider and presets apply immediately.","version":"1.0.0","config":null},
  {"id":"atlas-esc-music","name":"ESC Music Controller","icon":"music","description":"Управление треком из Spotify или другого плеера в меню паузы.","descriptionEn":"Control the current Windows media session from the pause menu.","scope":"Версия 1.0.0 для Windows. Обложка, пауза, предыдущий и следующий трек, перемотка.","scopeEn":"Version 1.0.0 for Windows. Cover art, play/pause, previous/next, and seeking.","version":"1.0.0","config":null},
  {"id":"atlas-ias","name":"In-Game Account Switcher","icon":"users","description":"Управление аккаунтами и переключение без перезапуска игры.","descriptionEn":"Manage and switch accounts without restarting the game.","scope":"Мод на основе IAS 9.0.7. Аккаунты хранятся в Atlas.","scopeEn":"Based on IAS 9.0.7. Accounts are stored in Atlas.","version":"9.0.7","config":"config/ias.json"},
  {"id":"atlas-saturation-plus","name":"Saturation Plus","icon":"utensils","description":"Расширенное насыщение, правила голода, команды и числовой HUD.","descriptionEn":"Extended saturation, hunger game rules, commands and numerical HUD.","scope":"Версия 1.3.1-1.21.2. Игровые правила работают в одиночной игре и на совместимом сервере; HUD получает данные от сервера.","scopeEn":"Version 1.3.1-1.21.2. Game rules run in single player or on a compatible server; the HUD receives server data.","version":"1.3.1-1.21.2","config":"config/saturation_plus-config.properties"},
  {"id":"atlas-mousetweaks","name":"Mouse Tweaks","icon":"mouse","description":"Перенос предметов перетаскиванием и колёсиком в инвентаре.","descriptionEn":"Drag and scroll to move items in inventory screens.","scope":"Официальная Mouse Tweaks 2.27. Настройки в config/MouseTweaks.cfg.","scopeEn":"Official Mouse Tweaks 2.27. Settings in config/MouseTweaks.cfg.","version":"2.27","config":"config/MouseTweaks.cfg"},
  {"id":"atlas-totemtweaks","name":"Totem Tweaks","icon":"sparkles","description":"Размер тотема в руке, анимация срабатывания и счётчик тотемов.","descriptionEn":"Held totem size, activation animation and totem count.","scope":"Версия 1.0.1. Команды /totemTweaks и /simulatePop. Настройки в config/totemtweaks.json.","scopeEn":"Version 1.0.1. /totemTweaks and /simulatePop. Settings in config/totemtweaks.json.","version":"1.0.1","config":"config/totemtweaks.json"},
  {"id":"atlas-inventoryhud","name":"Inventory HUD +","icon":"layout-grid","description":"Предметы в инвентаре, прочность экипировки и эффекты прямо на экране игры.","descriptionEn":"See inventory items, equipment durability, and active effects during play.","scope":"По версии 3.4.27. Настройка виджетов в меню модов игры.","scopeEn":"Based on 3.4.27. Customize the widgets from the in-game Mods menu.","version":"3.4.27","config":"config/inventoryhud.json"},
  {"id":"atlas-macrokeybinds","name":"Macro Keybinds","icon":"keyboard","description":"Горячие клавиши для команд, сообщений и подстановки текста в чат.","descriptionEn":"Shortcuts for commands, messages, and filling the chat input.","scope":"По версии 1.3.1. N открывает редактор; есть общие и серверные профили.","scopeEn":"Based on 1.3.1. Press N to open the editor for global and server profiles.","version":"1.3.1","config":"config/macrokeybinds.json"},
  {"id":"atlas-minimap","name":"Atlas Minimap","icon":"map","description":"Миникарта рельефа, радар и метки для каждого мира.","descriptionEn":"Terrain minimap, entity radar and per-world waypoints.","scope":"Y — настройки, B — новая метка, U — список меток, Z — увеличить карту.","scopeEn":"Y opens settings, B creates a waypoint, U opens waypoints, Z enlarges the map.","version":"1.0.0","config":"config/atlas-minimap.json"},
  {"id":"atlas-notenoughanimations","name":"Not Enough Animations","icon":"person-standing","description":"Анимации игрока от третьего лица и сглаживание движений.","descriptionEn":"Third-person player poses and smooth movement transitions.","scope":"Версия 1.12.5. Настройки в меню модов игры.","scopeEn":"Version 1.12.5. Configure it in the in-game Mods menu.","version":"1.12.5","config":"config/notenoughanimations.json"},
  {"id":"atlas-item-scroller","name":"Item Scroller","icon":"mouse-pointer","description":"Перенос предметов колёсиком, перетаскивание стопок и горячие клавиши инвентаря.","descriptionEn":"Scroll items between inventories, drag stacks, and use inventory hotkeys.","scope":"Версия 0.26.5. Настройки в меню модов игры.","scopeEn":"Version 0.26.5. Configure it in the in-game Mods menu.","version":"0.26.5","config":"config/itemscroller.json"},
  {"id":"atlas-cit-reborn","name":"CIT Reborn","icon":"layers","description":"Текстуры и модели предметов, брони, элитр и свечения из CIT-ресурспаков.","descriptionEn":"Custom item models, armor and elytra textures, and enchantment glints from CIT packs.","scope":"Версия 0.6.0. Настройки через /citreborn config или меню модов.","scopeEn":"Version 0.6.0. Open settings with /citreborn config or the Mods menu.","version":"0.6.0","config":"config/citreborn.json"},
  {"id":"atlas-chatpatches","name":"Chat Patches","icon":"message-square","description":"История чата, поиск, отметки времени и настройки сообщений.","descriptionEn":"Chat history, search, timestamps, and message settings.","scope":"Версия 8.0-alpha.8. Настройки в меню модов игры.","scopeEn":"Version 8.0-alpha.8. Configure it in the in-game Mods menu.","version":"8.0-alpha.8","config":"config/chatpatches.json"}
]);
const ADAPTERS = Object.freeze({zoom:'atlas-zoomify',classic_zoom:'atlas-zoomify'});
function checked(root,name){
  const target=path.resolve(root,name),rel=path.relative(root,target);
  if(!rel||path.isAbsolute(rel)||rel==='..'||rel.startsWith('..'+path.sep))throw Error('Unsafe mod path');
  let here=path.resolve(root);
  for(const part of ['',...rel.split(path.sep)]){if(part)here=path.join(here,part);try{if(fs.lstatSync(here).isSymbolicLink())throw Error('Mod paths cannot be links');}catch(e){if(e.code!=='ENOENT')throw e;}}
  return target;
}
function read(file,fallback,max=16384){try{if(fs.statSync(file).size>max)throw Error('Mod configuration is too large');return JSON.parse(fs.readFileSync(file,'utf8'));}catch(e){if(e.code==='ENOENT')return fallback;throw e;}}
function atomic(file,bytes){fs.mkdirSync(path.dirname(file),{recursive:true});const temp=file+'.tmp';if(fs.existsSync(temp)&&fs.lstatSync(temp).isSymbolicLink())throw Error('Unsafe temporary mod path');fs.writeFileSync(temp,bytes);fs.renameSync(temp,file);}
function registry(raw){
  if(raw?.schema!==1||!Array.isArray(raw.projects)||raw.projects.length>10000)throw Error('Unsupported Horizon catalogue');
  return raw.projects.filter(p=>p&&/^[a-z][a-z0-9_-]{0,95}$/.test(p.id)&&typeof p.name==='string'&&['mod','native-mod'].includes(p.kind)).map(p=>({id:p.id,name:p.name.slice(0,100),summary:String(p.summary||'').slice(0,500),kind:p.kind,author:Array.isArray(p.authors)?p.authors.slice(0,5).map(String).join(', '):'',version:String(p.versions?.[0]?.version||''),api:String(p.versions?.[0]?.api||''),page:'https://playhorizon.dev/mods/'+encodeURIComponent(p.id),port:Object.hasOwn(ADAPTERS,p.id)?ADAPTERS[p.id]:null}));
}
class ModManager {
  constructor(store,{fetch=globalThis.fetch}={}){
    this.store=store;this.fetch=fetch;this.projects=[];this.error=null;this.loading=false;this.cache=checked(store.dataRoot,'mod-catalog.json');
    try{const cache=read(this.cache,null,4*1024*1024);if(cache)this.projects=registry(cache);}catch{this.error='Не удалось прочитать кэш каталога.';}
  }
  home(id){this.store.assertInstanceAvailable(id);return this.store.managedDirectory('instances',id);}
  installed(id){const home=this.home(id),config=read(checked(home,'atlas-ports.json'),{schema:1,installed:[]});if(config.schema!==1||!Array.isArray(config.installed))throw Error('Unsupported Atlas port configuration');return new Set(config.installed.filter(id=>PORTS.some(p=>p.id===id)));}
  disabled(id){const file=checked(this.home(id),'atlas-mods.txt');try{if(fs.statSync(file).size>1024*1024)throw Error('Mod settings are too large');return new Set(fs.readFileSync(file,'utf8').split(/\r?\n/).map(l=>l.split(':')).filter(([key,value])=>key.trim().startsWith('mod.')&&value?.trim()==='false').map(([key])=>key.trim().slice(4)));}catch(e){if(e.code==='ENOENT')return new Set();throw e;}}
  syncPortFiles(id) {
    const home = this.home(id);
    const directory = checked(home, 'atlas-mods');
    const installed = this.installed(id);
    const disabled = this.disabled(id);
    if (fs.existsSync(directory)) {
      for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
        const match = /^(atlas-[a-z0-9-]+)\.atlas-port\.json$/.exec(entry.name);
        if (!entry.isFile() || !match || PORTS.some(port => port.id === match[1])) continue;
        const file = checked(directory, entry.name);
        let oldMarker;
        try { oldMarker = read(file, undefined); } catch { continue; }
        if (oldMarker?.format === 'atlas-client-built-in' && oldMarker.id === match[1]) fs.unlinkSync(file);
      }
    }
    for (const port of PORTS) {
      const file = checked(directory, `${port.id}.atlas-port.json`);
      const marker = { format: 'atlas-client-built-in', id: port.id };
      const current = read(file, undefined);
      if (current !== undefined && (current?.format !== marker.format || current.id !== marker.id)) {
        throw Error(`Файл ${path.basename(file)} занят. Atlas сохранил его без изменений.`);
      }
      if (installed.has(port.id)) {
        const entry = { ...marker, name: port.name, version: port.version, enabled: !disabled.has(port.id) };
        if (JSON.stringify(entry) !== JSON.stringify(current)) atomic(file, JSON.stringify(entry, null, 2) + '\n');
      } else if (current !== undefined) {
        fs.unlinkSync(file);
      }
    }
    return directory;
  }
  snapshot(id){let installed=new Set(),disabled=new Set(),error=this.error;try{installed=this.installed(id);disabled=this.disabled(id);}catch{error='Не удалось прочитать настройки модов сборки.';}return {instanceId:id,loading:this.loading,error,ports:PORTS.map(p=>({...p,installed:installed.has(p.id),enabled:installed.has(p.id)&&!disabled.has(p.id)})),horizon:this.projects.map(p=>({...p,installed:!!p.port&&installed.has(p.port),enabled:!!p.port&&installed.has(p.port)&&!disabled.has(p.port)}))};}
  change(id,source,project,action){
    this.home(id);if(!['install','remove','enable','disable'].includes(action))throw Error('Unknown mod action');
    const port=source==='atlas'?PORTS.find(p=>p.id===project)?.id:source==='horizon'?this.projects.find(p=>p.id===project)?.port:null;
    if(!port)throw Error('Этому моду нужна адаптация и нативная сборка Atlas.');
    const installed=this.installed(id);if(action==='install')installed.add(port);else if(action==='remove')installed.delete(port);else if(!installed.has(port))throw Error('Мод не установлен.');
    const home=this.home(id),flags=checked(home,'atlas-mods.txt');let text='';try{if(fs.statSync(flags).size>1024*1024)throw Error('Mod settings are too large');text=fs.readFileSync(flags,'utf8');}catch(e){if(e.code!=='ENOENT')throw e;}
    const lines=text.split(/\r?\n/).filter(l=>l&&l.split(':')[0].trim()!=='mod.'+port);lines.push('mod.'+port+':'+(!['remove','disable'].includes(action)));
    atomic(flags,lines.join('\n')+'\n');atomic(checked(home,'atlas-ports.json'),JSON.stringify({schema:1,installed:[...installed].sort()},null,2)+'\n');
  }
  async refresh(){
    if(this.loading)return;this.loading=true;this.error=null;
    try{const response=await this.fetch(INDEX_URL,{redirect:'error',signal:AbortSignal.timeout(20000)});if(!response.ok)throw Error('Catalogue request failed');let size=0;const chunks=[];for await(const chunk of response.body){size+=chunk.length;if(size>4*1024*1024)throw Error('Catalogue too large');chunks.push(chunk);}const raw=JSON.parse(Buffer.concat(chunks).toString('utf8'));const projects=registry(raw);atomic(this.cache,JSON.stringify(raw));this.projects=projects;}
    catch{this.error='Каталог Horizon недоступен. Показана сохранённая копия.';}finally{this.loading=false;}
  }
}
module.exports={ModManager,PORTS,registry,checked};
