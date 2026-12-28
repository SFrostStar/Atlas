'use strict';

function skinFace(url) {
  return `<span class="skin-face" aria-hidden="true"><img alt="" src="${url}"><img alt="" src="${url}"></span>`;
}

function profileAvatar(account) {
  const face = account?.skin?.url;
  return `<span class="profile-avatar" data-user-text>${face ? skinFace(face) : escapeHtml((account?.name || 'Atlas')[0].toUpperCase())}</span>`;
}

const wardrobe = (() => {
  const dialog = document.getElementById('skin-dialog');
  const form = document.getElementById('skin-form');
  let mounted;
  const current = view => view && view === mounted;
  const key = account => JSON.stringify([account?.id, account?.name, state.settings.language]);
  let tab = 'catalog';
  const tool = (action, glyph, label) => `<button type="button" class="bare" data-skin-action="${action}" title="${label}" aria-label="${label}">${icon(glyph)}</button>`;
  const modelName = model => model === 'slim' ? 'Тонкие руки' : 'Обычные руки';

  function page() {
    return `<section id="wardrobe">
      <div class="page-intro">
        <h1>Скины</h1>
        <div class="skin-tabs" role="group" aria-label="Скины">
          <button type="button" data-skin-tab="catalog">${icon('compass')}Каталог</button>
          <button type="button" data-skin-tab="local">${icon('shirt')}Мои скины</button>
        </div>
      </div>
      <div id="skin-catalog" hidden></div>
      <div class="skin-workspace" hidden>
        <section class="skin-stage">
          <div class="skin-stage-heading"><div><h2 id="skin-name" data-user-text></h2><button type="button" class="skin-credit" data-skin-action="source" hidden></button></div>
            <div id="skin-tools" hidden>${tool('rename','pencil','Переименовать')}${tool('delete','trash-2','Удалить')}</div>
          </div>
          <canvas id="skin-canvas" tabindex="0" aria-label="Поверни персонажа мышью или стрелками"></canvas>
          <div class="turn-controls">${tool('left','rotate-ccw','Повернуть влево')}${tool('reset','scan','Исходный ракурс')}${tool('right','rotate-cw','Повернуть вправо')}</div>
        </section>
        <div class="skin-library">
          <div class="skin-heading"><h3>Гардероб</h3><small id="skin-count" data-user-text></small></div>
          <input type="file" id="skin-upload" accept=".png,image/png" hidden>
          <button type="button" id="skin-drop" data-skin-action="import">${icon('image-plus')}<span><strong>Добавить скин</strong><small>Выбери или перетащи PNG 64×64 или 64×32</small></span></button>
          <div id="skin-list" role="group" aria-label="Мои скины"></div>
          <div class="skin-options">
            <div class="arm-options" role="group" aria-label="Модель персонажа">
              ${['classic','slim'].map(model => `<button type="button" data-skin-model="${model}"><span class="arm-sample" aria-hidden="true"></span>${modelName(model)}</button>`).join('')}
            </div>
            <div id="skin-detail" class="subtitle" role="status"></div>
            <div class="skin-actions">
              <button type="button" class="button secondary" data-skin-action="clear" hidden>${icon('undo-2')}Вернуть скин игры</button>
              <button type="button" class="button primary" data-skin-action="apply" disabled>Применить</button>
            </div>
          </div>
        </div>
      </div>
    </section>`;
  }

  function unmount() {
    if (!mounted) return;
    const support = mounted.root.querySelector('#support-notice');
    if (support) document.querySelector('.app-shell').append(support);
    mounted.preview?.destroy();
    mounted.catalog?.destroy();
    if (dialog.open) dialog.close();
    mounted = null;
  }

  function paint(view, redraw = true) {
    if (!current(view)) return;
    const { skin, model, account } = view;
    const active = account.skin;
    const applied = active?.id === skin.id && active.model === model;
    const list = document.getElementById('skin-list');
    const focused = list.contains(document.activeElement);
    const scroll = list.scrollTop;
    list.innerHTML = view.items.map(it => `<button type="button" class="skin-choice" data-skin="${it.id}" aria-pressed="${skin.id === it.id}">
      ${skinFace(it.url)}<span class="skin-info"><strong data-user-text>${escapeHtml(it.name)}</strong><small>${it.builtin ? 'Atlas' : it.catalog ? 'Mosaicary' : 'Мой скин'}</small></span>
      ${active?.id === it.id ? `<span class="equipped">${icon('check')}<span>Надет</span></span>` : ''}
    </button>`).join('');
    list.scrollTop = scroll;
    const selected = list.querySelector('[aria-pressed="true"]');
    if (focused) selected.focus({preventScroll:true});
    if (selected.offsetTop < list.scrollTop || selected.offsetTop + selected.offsetHeight > list.scrollTop + list.clientHeight) {
      list.scrollTop = Math.max(0, selected.offsetTop - 4);
    }
    document.getElementById('skin-count').textContent = view.items.length;
    document.getElementById('skin-name').textContent = skin.name;
    const credit = view.root.querySelector('.skin-credit');
    credit.hidden = !skin.catalog;
    if (skin.catalog) {
      credit.innerHTML = `<span data-user-text>${escapeHtml(['Mosaicary',skin.catalog.by,skin.catalog.license].filter(Boolean).join(' · '))}</span>${icon('arrow-up-right')}`;
    }
    document.getElementById('skin-tools').hidden = skin.builtin;
    for (const button of document.querySelectorAll('[data-skin-model]')) {
      button.setAttribute('aria-pressed', String(button.dataset.skinModel === model));
      button.disabled = skin.height === 32 && button.dataset.skinModel === 'slim';
    }
    const apply = document.querySelector('[data-skin-action="apply"]');
    apply.disabled = applied || view.busy;
    apply.innerHTML = applied ? icon('check') + 'Скин надет' : 'Применить';
    document.querySelector('[data-skin-action="clear"]').hidden = !active;
    document.getElementById('skin-detail').textContent = tr(skin.height === 32
      ? 'Для PNG 64×32 доступны только обычные руки.'
      : 'Скин виден только тебе. Изменения появятся при следующем запуске игры.');
    if (redraw) {
      view.preview?.destroy();
      view.preview = AtlasSkinPreview.mount(document.getElementById('skin-canvas'), skin.url, model);
      const preview = view.preview;
      preview.ready.then(ok => {
        if (!ok && current(view) && view.preview === preview) {
          apply.disabled = true;
          document.getElementById('skin-detail').textContent = tr('Не удалось показать скин.');
        }
      });
    }
    hydrateIcons();
    AtlasI18n.translateTree(view.root, state.settings.language);
  }

  function select(view, id) {
    if (!current(view)) return;
    const active = view.account.skin;
    view.skin = view.items.find(it => it.id === id) || view.items[0];
    view.model = view.skin.id === active?.id ? active.model : view.skin.model;
    paint(view);
  }

  function open(next) {
    tab = next;
    const view = mounted;
    if (!view) return;
    const online = tab === 'catalog';
    view.root.querySelectorAll('[data-skin-tab]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.skinTab === tab)));
    const catalog = view.root.querySelector('#skin-catalog');
    catalog.hidden = !online;
    view.root.querySelector('.skin-workspace').hidden = online;
    if (online) {
      view.preview?.destroy();
      view.preview = null;
      view.catalog ??= mountSkinCatalog(catalog, view.account);
    } else if (view.items) select(view, view.account.skin?.id);
    document.getElementById('content').scrollTop = 0;
  }

  async function loadItems(view) {
    const revision = ++view.revision;
    const items = await invoke(() => window.atlas.getSkins());
    if (!current(view) || revision !== view.revision) return;
    view.items = items;
    if (!items) {
      view.root.querySelector('.skin-workspace').textContent = tr('Не удалось открыть гардероб. Сохранённые файлы не изменены.');
    } else if (tab === 'local') select(view, view.account.skin?.id);
  }

  function sync(account) {
    const view = mounted;
    if (!view || !account) return;
    const old = view.account.skin;
    if (old?.id === account.skin?.id && old?.model === account.skin?.model && old?.catalogId === account.skin?.catalogId) return;
    view.account = account;
    view.catalog?.sync(account);
    loadItems(view);
  }

  function mount(account) {
    const root = document.getElementById('wardrobe');
    const view = mounted = {root, account, key: key(account), revision:0};
    if (state.settings.theme === 'dark') root.querySelector('.page-intro').append(document.getElementById('support-notice'));
    if (!account) {
      root.querySelector('.skin-tabs').replaceWith(tr('Сначала добавь профиль.'));
      return;
    }
    root.querySelectorAll('[data-skin-tab]').forEach(b => b.addEventListener('click', () => open(b.dataset.skinTab)));
    open(tab);
    root.addEventListener('dragover', event => {
      if (!event.dataTransfer.types.includes('Files')) return;
      event.preventDefault();
      root.classList.add('dragging');
    });
    root.addEventListener('dragleave', event => {
      if (!root.contains(event.relatedTarget)) root.classList.remove('dragging');
    });
    root.addEventListener('drop', event => {
      event.preventDefault();
      root.classList.remove('dragging');
      importFile(view, event.dataTransfer.files);
    });
    document.getElementById('skin-upload').addEventListener('change', event => {
      importFile(view, event.target.files);
      event.target.value = '';
    });
    loadItems(view);
  }

  async function importFile(view, files) {
    if (!current(view) || view.busy || !view.items || !files.length) return;
    const file = files[0];
    if (files.length !== 1) return notify('Добавляй по одному PNG за раз.', true);
    if (file.size > 1024 * 1024) return notify('Выбери PNG-скин 64×64 или 64×32 до 1 МБ.', true);
    view.busy = true;
    try {
      const result = await invoke(async () => window.atlas.importSkin(file.name, new Uint8Array(await file.arrayBuffer())));
      if (result && current(view)) {
        view.items = result.items;
        view.busy = false;
        if (tab !== 'local') open('local');
        select(view, result.id);
        notify(result.duplicate ? 'Этот скин уже есть в гардеробе.' : 'Скин добавлен в гардероб.');
      }
    } finally { view.busy = false; }
  }

  function edit(view, remove) {
    if (remove && state.accounts.accounts.some(a => a.skin?.id === view.skin.id)) {
      return notify('Сначала сними скин со всех профилей.', true);
    }
    document.getElementById('skin-dialog-title').textContent = tr(remove ? 'Удалить скин из гардероба?' : 'Переименовать скин');
    form.querySelector('label').hidden = remove;
    form.querySelector('.subtitle').hidden = !remove;
    const input = form.elements.namedItem('name');
    input.disabled = remove;
    input.value = view.skin.name;
    form.querySelector('.form-error').textContent = '';
    const submit = form.querySelector('[type="submit"]');
    submit.className = 'button ' + (remove ? 'danger' : 'primary');
    submit.textContent = tr(remove ? 'Удалить' : 'Сохранить');
    dialog.showModal();
    if (!remove) input.select();
  }

  form.addEventListener('submit', async event => {
    event.preventDefault();
    const view = mounted;
    if (!view || view.busy) return;
    const input = form.elements.namedItem('name');
    view.busy = true;
    try {
      const items = await window.atlas.editSkin(view.skin.id, input.disabled ? null : input.value);
      if (!current(view)) return;
      dialog.close();
      view.items = items;
      view.busy = false;
      if (input.disabled) select(view, view.account.skin?.id);
      else {
        view.skin = items.find(it => it.id === view.skin.id);
        paint(view, false);
      }
    } catch (error) {
      form.querySelector('.form-error').textContent = tr(error.message.replace(/^Error invoking remote method '[^']+': Error: /,''));
    } finally { view.busy = false; }
  });

  document.addEventListener('click', async event => {
    const button = event.target.closest('[data-skin],[data-skin-model],[data-skin-action]');
    const view = mounted;
    if (!button || !view?.skin || view.busy) return;
    if (button.dataset.skin) return select(view, button.dataset.skin);
    if (button.dataset.skinModel) {
      view.model = button.dataset.skinModel;
      return paint(view);
    }
    switch (button.dataset.skinAction) {
      case 'left': return view.preview.rotate(-45);
      case 'right': return view.preview.rotate(45);
      case 'reset': return view.preview.reset();
      case 'import': return document.getElementById('skin-upload').click();
      case 'source': return invoke(() => window.atlas.skinSource(view.skin.catalog?.id));
      case 'rename': return edit(view, false);
      case 'delete': return edit(view, true);
      case 'close': return dialog.close();
      case 'apply':
      case 'clear': {
        view.busy = true;
        const clear = button.dataset.skinAction === 'clear';
        await invoke(() => window.atlas.applySkin(view.account.id, clear ? null : view.skin.id, view.model),
          clear ? 'Скин игры восстановлен.' : 'Скин применится при следующем запуске игры.');
        view.busy = false;
        break;
      }
    }
  });
  return { page, mount, unmount, sync, open, matches: account => mounted?.key === key(account) };
})();
