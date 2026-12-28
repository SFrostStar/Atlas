'use strict';

(() => {
  const rad = Math.PI / 180;
  const homeYaw = 26, homePitch = 10;

  // Box coordinates and UVs follow the client's atlas-cosmetics player_model.
  // X points right on screen, Y down, Z toward the camera.
  function model(slim, legacy, hat) {
    const parts = [];
    function part(x, y, w, h, d, base, outer, roll = 0, swing = 0, mirror = false) {
      const head = h === 8;
      const pivot = head ? h : y >= 4 ? 0 : 2;
      const cr = Math.cos(roll * rad), sr = Math.sin(roll * rad);
      const cs = Math.cos(swing * rad), ss = Math.sin(swing * rad);
      function layer([u, v], padding) {
        const corners = Array.from({ length: 8 }, (_, i) => {
          const dx = ((i & 1) ? 1 : -1) * (w / 2 + padding) * (mirror ? -1 : 1);
          const dy = ((i & 2) ? h + padding : -padding) - pivot;
          const dz = ((i & 4) ? 1 : -1) * (d / 2 + padding);
          const lean = dy * cs - dz * ss;
          return [x + dx * cr + lean * sr, y + pivot + lean * cr - dx * sr, dy * ss + dz * cs];
        });
        // Three corners of each quad in texture order: top-left, top-right, bottom-left.
        const faces = [
          [4, 5, 6, u + d, v + d, w, h],
          [1, 0, 3, u + d * 2 + w, v + d, w, h],
          [0, 4, 2, u, v + d, d, h],
          [5, 1, 7, u + d + w, v + d, d, h],
          [0, 1, 4, u + d, v, w, d, 1],
          [2, 3, 6, u + d + w, v, w, d, -1],
        ];
        parts.push({ corners, faces, head, mirror, padding });
      }
      layer(base, 0);
      if (head ? hat : !legacy) layer(outer, head ? 0.5 : 0.25);
    }
    const arm = slim ? 3 : 4, shoulder = slim ? -7.5 : -8;
    part(0, -16, 8, 8, 8, [0, 0], [32, 0], 1.5);
    part(0, -8, 8, 12, 4, [16, 16], [16, 32]);
    part(-4 - arm / 2, shoulder, arm, 12, 4, [40, 16], [40, 32], -6, 5);
    part(4 + arm / 2, shoulder, arm, 12, 4, legacy ? [40, 16] : [32, 48], [48, 48], 6, -5, legacy);
    part(-1.9, 4, 4, 12, 4, [0, 16], [0, 32], -3, -6);
    part(1.9, 4, 4, 12, 4, legacy ? [0, 16] : [16, 48], [0, 48], 3, 6, legacy);
    return parts;
  }

  function render(frame, depth, texture, parts, yaw, pitch) {
    const { width, height, data } = frame;
    const scale = height / 38, cp = Math.cos(pitch * rad), sp = Math.sin(pitch * rad);
    depth.fill(-Infinity);
    data.fill(0);
    const layers = [];
    for (const { corners, faces, head, mirror, padding } of parts) {
      const angle = (yaw - (head ? 8 : 0)) * rad;
      const ca = Math.cos(angle), sa = Math.sin(angle);
      const points = corners.map(([x, y, z]) => {
        const near = z * ca - x * sa;
        return [width / 2 + scale * (x * ca + z * sa), height / 2 + scale * (y * cp + near * sp), near * cp - y * sp];
      });
      for (const [a, b, c, u, v, w, h, cap] of faces) {
        const [x, y, z] = points[a];
        const bx = points[b][0] - x, by = points[b][1] - y, bz = points[b][2] - z;
        const cx = points[c][0] - x, cy = points[c][1] - y, cz = points[c][2] - z;
        const area = bx * cy - by * cx;
        if (area * (mirror ? -1 : 1) * (cap || 1) <= 1e-6) continue;
        const size = (w + 2 * padding) * (h + 2 * padding);
        const facing = Math.abs(area) / (size * scale * scale);
        const side = (by * cz - bz * cy) * (mirror ? -1 : 1) / (size * scale);
        const shade = cap ? (cap > 0 ? 1 : 0.64) : 0.59 + 0.39 * facing + 0.09 * side;
        const dim = !head && !cap ? (w === 8 ? 0.19 : 0.12) : 0;
        const face = { dim, x, y, z, bx, by, bz, cx, cy, cz, area, u, v, w, h, shade, padding };
        if (padding) layers.push(face);
        else raster(face);
      }
    }
    // Opaque body first. A depth test keeps sleeves, jacket and hair on their
    // own side of the model, including where two moving limbs overlap.
    const centre = f => f.z + (f.bz + f.cz) / 2;
    layers.sort((a, b) => centre(a) - centre(b)).forEach(raster);

    function raster({ dim, x, y, z, bx, by, bz, cx, cy, cz, area, u, v, w, h, shade, padding }) {
      const left = Math.max(0, Math.floor(x + Math.min(0, bx) + Math.min(0, cx)));
      const right = Math.min(width, Math.ceil(x + Math.max(0, bx) + Math.max(0, cx)));
      const top = Math.max(0, Math.floor(y + Math.min(0, by) + Math.min(0, cy)));
      const bottom = Math.min(height, Math.ceil(y + Math.max(0, by) + Math.max(0, cy)));
      for (let row = top; row < bottom; row++) {
        const dy = row + 0.5 - y;
        for (let col = left; col < right; col++) {
          const dx = col + 0.5 - x;
          const s = (dx * cy - dy * cx) / area, t = (dy * bx - dx * by) / area;
          if (s < -1e-7 || s > 1.0000001 || t < -1e-7 || t > 1.0000001) continue;
          const pixel = row * width + col, near = z + s * bz + t * cz;
          if (near < depth[pixel]) continue;
          const tx = u + Math.min(w - 1, (s * w) | 0), ty = v + Math.min(h - 1, (t * h) | 0);
          const src = (ty * 64 + tx) * 4, dst = pixel * 4;
          const alpha = padding ? texture[src + 3] : 255;
          if (!alpha) continue;
          depth[pixel] = near;
          const tone = shade * (1 - dim * Math.max(0, 1 - t * 3));
          if (alpha === 255) {
            data[dst] = texture[src] * tone;
            data[dst + 1] = texture[src + 1] * tone;
            data[dst + 2] = texture[src + 2] * tone;
            data[dst + 3] = 255;
            continue;
          }
          const behind = data[dst + 3] * (1 - alpha / 255);
          for (let i = 0; i < 3; i++) data[dst + i] = (texture[src + i] * tone * alpha + data[dst + i] * behind) / (alpha + behind);
          data[dst + 3] = alpha + behind;
        }
      }
    }
  }

  function mount(canvas, dataURL, type) {
    const ctx = canvas.getContext('2d');
    const buffer = new OffscreenCanvas(64, 64);
    const surface = buffer.getContext('2d', { willReadFrequently: true });
    const events = new AbortController();
    const { signal } = events;
    let yaw = homeYaw, pitch = homePitch, drag, queued, texture, parts, frame, depth;
    const { touchAction, cursor } = canvas.style;
    canvas.style.touchAction = 'none';
    canvas.style.cursor = 'grab';
    ctx.clearRect(0, 0, canvas.width, canvas.height);

    function draw() {
      if (!parts || signal.aborted || !canvas.clientWidth || !canvas.clientHeight) return;
      const width = Math.round(canvas.clientWidth * devicePixelRatio);
      const height = Math.round(canvas.clientHeight * devicePixelRatio);
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
      const unit = Math.min(width / 22, height / 38);
      // Supersample only the model, not the entire wardrobe, and reuse the buffers on drag.
      const density = Math.min(30, Math.ceil(unit * 2));
      if (!frame || frame.height !== density * 38) {
        buffer.width = density * 22;
        buffer.height = density * 38;
        frame = surface.createImageData(buffer.width, buffer.height);
        depth = new Float32Array(buffer.width * buffer.height);
      }
      render(frame, depth, texture, parts, yaw, pitch);
      surface.putImageData(frame, 0, 0);
      ctx.clearRect(0, 0, width, height);
      ctx.save();
      ctx.translate(width / 2, height / 2 + unit * 16.2 * Math.cos(pitch * rad));
      ctx.scale(unit * 8.2, unit * 1.65);
      const shadow = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
      shadow.addColorStop(0, 'rgba(0,0,0,.48)');
      shadow.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = shadow;
      ctx.fillRect(-1, -1, 2, 2);
      ctx.restore();
      ctx.drawImage(buffer, width / 2 - unit * 11, height / 2 - unit * 19, unit * 22, unit * 38);
    }

    async function load() {
      if (typeof dataURL !== 'string' || !dataURL.startsWith('data:image/png;base64,')) return false;
      const image = new Image();
      image.src = dataURL;
      try { await image.decode(); } catch { return false; }
      const legacy = image.naturalHeight === 32;
      if (signal.aborted || image.naturalWidth !== 64 || (!legacy && image.naturalHeight !== 64)) return false;
      surface.drawImage(image, 0, 0);
      texture = surface.getImageData(0, 0, 64, 64).data;
      // Match process_legacy_skin: mirror limbs and clear an entirely opaque legacy hat.
      const hat = !legacy || surface.getImageData(32, 0, 32, 32).data.some((alpha, i) => i % 4 === 3 && alpha < 128);
      parts = model(!legacy && type === 'slim', legacy, hat);
      draw();
      return true;
    }

    function redraw() {
      if (!queued && !signal.aborted) queued = requestAnimationFrame(() => { queued = null; draw(); });
    }
    function reset() {
      yaw = homeYaw;
      pitch = homePitch;
      redraw();
    }
    function rotate(degrees, tilt = 0) {
      yaw = (yaw + degrees) % 360;
      pitch = Math.max(-30, Math.min(35, pitch + tilt));
      redraw();
    }
    canvas.addEventListener('pointerdown', event => {
      if (!event.isPrimary || event.button !== 0) return;
      canvas.setPointerCapture(event.pointerId);
      drag = { id: event.pointerId, x: event.clientX, y: event.clientY };
      canvas.style.cursor = 'grabbing';
    }, { signal });
    canvas.addEventListener('pointermove', event => {
      if (event.pointerId !== drag?.id) return;
      rotate((event.clientX - drag.x) * 0.85, (event.clientY - drag.y) * 0.45);
      drag.x = event.clientX;
      drag.y = event.clientY;
    }, { signal });
    canvas.addEventListener('lostpointercapture', () => {
      drag = null;
      canvas.style.cursor = 'grab';
    }, { signal });
    canvas.addEventListener('keydown', event => {
      if (event.key === 'Home') reset();
      else if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') rotate(event.key === 'ArrowLeft' ? -15 : 15);
      else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') rotate(0, event.key === 'ArrowUp' ? 5 : -5);
      else return;
      event.preventDefault();
    }, { signal });
    const observer = new ResizeObserver(redraw);
    observer.observe(canvas, { box: 'device-pixel-content-box' });
    const ready = load();
    function destroy() {
      if (signal.aborted) return;
      events.abort();
      observer.disconnect();
      cancelAnimationFrame(queued);
      if (drag && canvas.hasPointerCapture(drag.id)) canvas.releasePointerCapture(drag.id);
      canvas.style.touchAction = touchAction;
      canvas.style.cursor = cursor;
      frame = depth = texture = parts = null;
      buffer.width = buffer.height = 0;
    }
    return { ready, destroy, rotate, reset };
  }

  window.AtlasSkinPreview = Object.freeze({ mount });
})();
