'use strict';

function mountSkinCatalog(root, account) {
  const filter = (key, title, options) => `<select name="${key}" aria-label="${title}">${Object.entries(options).map(([value,label]) =>
    `<option value="${value}">${label}</option>`).join('')}</select>`;
  root.innerHTML = `<div class="catalog-filters">
    <label>${icon('search')}<input name="query" type="search" maxlength="100" autocomplete="off" placeholder="Поиск по названию или нику" aria-label="Поиск скинов"></label>
    ${filter('category','Категория',{'':'Все категории',boys:'Парни',girls:'Девушки',creatures:'Существа',characters:'Персонажи'})}
    ${filter('arms','Модель персонажа',{'':'Все модели',classic:'Обычные руки',slim:'Тонкие руки'})}
    ${filter('sort','Сортировка',{popular:'Популярные',new:'Новые',downloads:'По скачиваниям'})}
  </div>
  <div class="catalog-meta"><span id="catalog-total" role="status"></span>
    <button class="skin-credit" type="button" data-catalog-source>Каталог от Mosaicary${icon('arrow-up-right')}</button>
    <div class="catalog-pages"></div>
  </div>
  <div class="skin-grid" aria-busy="true"></div>
  <div class="catalog-pages"></div>
  <dialog id="skin-inspect" aria-labelledby="preview-title">
    <div class="dialog-top"><h2 id="preview-title" data-user-text></h2><button class="bare" type="button" data-preview-close aria-label="Закрыть">${icon('x')}</button></div>
    <button type="button" data-catalog-source class="skin-credit"><span data-user-text></span>${icon('arrow-up-right')}</button>
    <div class="inspect-stage"><canvas tabindex="0" aria-label="Поверни персонажа мышью или стрелками"></canvas><p role="status"></p></div>
    <div class="preview-actions"><span class="subtitle"></span><button type="button" class="button primary" data-wear></button></div>
    <p class="subtitle">Скин виден только тебе. Изменения появятся при следующем запуске игры.</p>
  </dialog>`;

  const grid = root.querySelector('.skin-grid');
  const filters = root.querySelector('.catalog-filters');
  const total = root.querySelector('#catalog-total');
  const modal = root.querySelector('dialog');
  const canvas = modal.querySelector('canvas');
  const previewStatus = modal.querySelector('[role="status"]');
  const message = error => tr(error.message.replace(/^Error invoking remote method '[^']+': Error: /, ''));
  let page = 1, version = 0, debounce, preview, activePreview, busy = null, entries = [];
  const pictures = new IntersectionObserver(changes => {
    for (const {target, isIntersecting} of changes) {
      if (!isIntersecting) continue;
      pictures.unobserve(target);
      window.atlas.skinPicture(target.dataset.picture).then(url => {
        if (!target.isConnected) return;
        target.onload = () => target.parentElement.classList.add('ready');
        target.src = url;
      }).catch(() => {
        if (target.isConnected) target.parentElement.classList.add('missing');
      });
    }
  }, {root:document.getElementById('content'), rootMargin:'100px'});

  function sync(next) {
    account = next;
    for (const button of root.querySelectorAll('[data-wear]')) {
      const id = button.dataset.wear;
      const active = account.skin?.catalogId === id;
      const working = id === busy;
      button.disabled = active || Boolean(busy);
      button.classList.toggle('equipped', active);
      button.textContent = tr(working ? 'Загрузка…' : active ? 'Надет' : 'Надеть');
    }
  }

  function status(label, retry) {
    grid.innerHTML = `<div class="catalog-message">${icon(retry ? 'cloud-off' : 'search')}<p>${escapeHtml(label)}</p>
      <button type="button" class="button secondary" data-retry="${retry ? 'retry' : 'reset'}">${tr(retry ? 'Повторить' : 'Сбросить фильтры')}</button></div>`;
    hydrateIcons();
  }

  async function query(number = 1) {
    const seq = ++version;
    clearTimeout(debounce);
    pictures.disconnect();
    page = number;
    grid.setAttribute('aria-busy', 'true');
    total.textContent = tr('Загрузка…');
    grid.innerHTML = '<div class="skin-card skeleton"></div>'.repeat(12);
    root.querySelectorAll('.catalog-pages').forEach(el => el.replaceChildren());
    const params = Object.fromEntries([...filters.querySelectorAll('[name]')].map(field => [field.name,field.value]));
    try {
      const result = await window.atlas.skinCatalog({...params,page});
      if (seq !== version) return;
      entries = result.skins;
      total.textContent = tr('Найдено') + ' · ' + result.total.toLocaleString(state.settings.language);
      if (!entries.length) {
        status(tr('По этому запросу скинов нет.'), false);
        return;
      }
      const pages = `<button class="bare" type="button" data-step="-1" aria-label="${tr('Предыдущая страница')}" ${page <= 1 ? 'disabled':''}>${icon('chevron-left')}</button>
        <span data-user-text>${page} / ${result.pages}</span>
        <button class="bare" type="button" data-step="1" aria-label="${tr('Следующая страница')}" ${page >= result.pages ? 'disabled':''}>${icon('chevron-right')}</button>`;
      root.querySelectorAll('.catalog-pages').forEach(el => {el.innerHTML=pages;});
      grid.innerHTML = entries.map(skin => `<article class="skin-card">
        <button type="button" class="catalog-preview" data-preview="${skin.id}" title="${tr('Примерить в 3D')}">
          <span class="catalog-image">${icon('shirt')}<img data-picture="${skin.id}" alt=""></span>
          <strong data-user-text>${escapeHtml(skin.name)}</strong>
          <span class="catalog-by" data-user-text>${escapeHtml(skin.by)}</span>
          <span class="preview-hint" aria-hidden="true">${icon('rotate-3d')}</span>
        </button>
        <button type="button" class="button secondary" data-wear="${skin.id}"></button>
      </article>`).join('');
      grid.querySelectorAll('img').forEach(img => pictures.observe(img));
      sync(account);
      hydrateIcons();
    } catch (error) {
      if (seq !== version) return;
      entries = [];
      total.textContent = '';
      status(message(error), true);
    } finally {
      if (seq === version) grid.setAttribute('aria-busy', 'false');
    }
  }

  function closePreview() {
    activePreview = null;
    preview?.destroy();
    preview = null;
    canvas.hidden = true;
  }

  async function inspect(skin) {
    closePreview();
    activePreview = skin;
    modal.querySelector('h2').textContent = skin.name;
    modal.querySelector('.skin-credit span').textContent = [skin.author || skin.by,skin.license,'Mosaicary'].filter(Boolean).join(' · ');
    modal.querySelector('.skin-credit').dataset.catalogSource = skin.id;
    modal.querySelector('.preview-actions span').textContent = tr(skin.model === 'slim' ? 'Тонкие руки' : 'Обычные руки');
    modal.querySelector('[data-wear]').dataset.wear = skin.id;
    previewStatus.textContent = tr('Загрузка…');
    sync(account);
    modal.showModal();
    try {
      const url = await window.atlas.skinPreview(skin.id);
      if (!modal.open || skin !== activePreview) return;
      canvas.hidden = false;
      preview = AtlasSkinPreview.mount(canvas, url, skin.model);
      const ready = await preview.ready;
      if (skin !== activePreview) return;
      previewStatus.textContent = ready ? '' : tr('Не удалось показать скин.');
      if (ready) canvas.focus({preventScroll:true});
    } catch (error) {
      if (skin === activePreview) previewStatus.textContent = message(error);
    }
  }

  modal.addEventListener('close', closePreview);
  modal.addEventListener('click', event => {
    if (event.target !== modal) return;
    const box = modal.getBoundingClientRect();
    if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) modal.close();
  });
  filters.addEventListener('input', event => {
    if (event.target.name !== 'query') return;
    ++version;
    clearTimeout(debounce);
    debounce = setTimeout(() => query(), 320);
  });
  filters.addEventListener('change', event => {
    if (event.target.matches('select')) query();
  });
  filters.addEventListener('keydown', event => {
    if (event.key === 'Enter' && event.target.name === 'query') query();
  });
  root.addEventListener('click', async event => {
    const button = event.target.closest('button');
    if (!button) return;
    const data = button.dataset;
    if ('catalogSource' in data) return invoke(() => window.atlas.skinSource(data.catalogSource || null));
    if ('previewClose' in data) return modal.close();
    if ('retry' in data) {
      if (data.retry === 'retry') return query(page);
      for (const field of filters.querySelectorAll('[name]')) field.value = field.options?.[0].value || '';
      return query();
    }
    if (data.step) {
      document.getElementById('content').scrollTop = 0;
      return query(page + Number(data.step));
    }
    if (data.preview) return inspect(entries.find(skin => skin.id === data.preview));
    if (data.wear && !busy) {
      busy = data.wear;
      sync(account);
      const result = await invoke(() => window.atlas.wearSkin(account.id, busy), 'Скин виден только тебе. Изменения появятся при следующем запуске игры.');
      busy = null;
      if (!root.isConnected) return;
      sync(account);
      if (modal.open) {
        if (result) modal.close();
        else previewStatus.textContent = document.getElementById('toast').textContent;
      }
    }
  });
  hydrateIcons();
  AtlasI18n.translateTree(root, state.settings.language);
  query();
  return {sync, destroy() {
    version++;
    clearTimeout(debounce);
    pictures.disconnect();
    closePreview();
    if (modal.open) modal.close();
  }};
}
