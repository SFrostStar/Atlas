'use strict';
const launcherAccents = { orange: ['#ff8a3d','#ffa363','Оранжевый'], blue: ['#70a7ff','#97bfff','Синий'], green: ['#55c69a','#7eddb6','Зелёный'], violet: ['#b298f9','#c8b5ff','Фиолетовый'], rose: ['#f28cb0','#ffb0cb','Розовый'] };
const tr = text => AtlasI18n.t(text,state?.settings?.language || 'ru');
function applyAppearance() {
  const settings = state.settings;
  const root = document.documentElement;
  root.lang = settings.language;
  root.dataset.theme = settings.theme;
  root.dataset.hero = settings.heroStyle;
  root.dataset.heroText = String(settings.showHeroText);
  root.dataset.reducedMotion = String(settings.reducedMotion);
  const colors = settings.theme === 'mono' ? ['#f2f2f2','#dedede'] : launcherAccents[settings.accentColor] || launcherAccents.orange;
  root.style.setProperty('--orange', colors[0]);
  root.style.setProperty('--orange-hover', colors[1]);
}
function settingsSelect(key, values, labels) {
  return `<select data-setting="${key}" aria-label="${escapeHtml(labels.title)}">${values.map((value,index)=>`<option value="${value}" ${state.settings[key]===value?'selected':''}>${escapeHtml(labels[index])}</option>`).join('')}</select>`;
}
function appearanceSettingsPanel() {
  return `<section class="panel"><div class="panel-heading">${icon('palette')}<h3>Оформление</h3></div>
  <div class="settings-row theme-row"><strong>Тема лаунчера</strong><div class="theme-choices" role="group" aria-label="Тема лаунчера">
    ${[['dark','Atlas'],['mono','Монохром']].map(([id,label]) => `<button type="button" class="theme-choice" data-theme-choice="${id}" aria-pressed="${state.settings.theme===id}">
      <span class="theme-sample" aria-hidden="true"></span>${label}${icon('check')}</button>`).join('')}
  </div></div>
  <div class="settings-row"><strong>Язык лаунчера</strong>${settingsSelect('language',['ru','en'],{0:'Русский',1:'English',title:'Язык лаунчера'})}</div>
  <div class="settings-row accent-row"><strong>Акцентный цвет</strong><div class="accent-options" role="group" aria-label="Акцентный цвет">${Object.entries(launcherAccents).map(([id,[color,,name]])=>`<button type="button" class="accent-choice" style="--swatch:${color}" data-action="set-accent" data-accent="${id}" aria-label="${name}" aria-pressed="${state.settings.accentColor===id}">${state.settings.accentColor===id?icon('check'):''}</button>`).join('')}</div></div></section>
  <section class="panel"><div class="panel-heading">${icon('sliders-horizontal')}<h3>Персонализация</h3></div>
  <div class="settings-row"><strong>Фон главной</strong>${settingsSelect('heroStyle',['landscape','minimal'],{0:'Пейзаж',1:'Минимализм',title:'Фон главной'})}</div>
  ${appearanceToggle('showHeroText','Текст на главной',state.settings.showHeroText)}
  ${appearanceToggle('reducedMotion','Анимации интерфейса',!state.settings.reducedMotion,true)}</section>`;
}
function appearanceToggle(key,label,checked,invert=false) {
  return `<div class="settings-row"><strong>${label}</strong><label class="switch"><input type="checkbox" data-setting="${key}" ${invert?'data-invert="true"':''} ${checked?'checked':''} aria-label="${label}"><span class="switch-track"></span></label></div>`;
}
function memorySettingsPanel() {
  const instance = selected();
  const current = Math.max(1, Math.min(32, Math.round((instance.memoryMb || 4096) / 1024)));
  return `<section class="panel"><div class="panel-heading">${icon('memory-stick')}<h3>Память сборки</h3><span class="tag" data-user-text>${escapeHtml(instance.name)}</span></div>
  <div class="memory-control"><div class="memory-heading"><label for="instance-memory">Лимит RAM</label><output id="memory-value" for="instance-memory" data-user-text>${current} ${tr('ГБ')}</output></div>
  <input type="range" id="instance-memory" name="instance-memory" min="1" max="32" step="1" value="${current}" style="--memory-fill:${(current-1)/31*100}%" aria-valuetext="${current} ${tr('ГБ')}" aria-describedby="memory-note">
  <div class="memory-scale" aria-hidden="true"><span>1 ${tr('ГБ')}</span><span>32 ${tr('ГБ')}</span></div><p id="memory-note" class="subtitle">Применится при следующем запуске.</p></div></section>`;
}
function statDuration(ms) {
  const minutes = Math.floor(ms / 60000);
  if (!minutes && ms > 0) return `${Math.max(1, Math.floor(ms / 1000))} ${tr('сек')}`;
  const hours = Math.floor(minutes / 60);
  return (hours ? `${hours} ${tr('ч')} ` : '') + `${minutes % 60} ${tr('мин')}`;
}
function statisticsPanel() {
  const data = state.statistics;
  if (!data) return '';
  const locale = state.settings.language === 'en' ? 'en-US' : 'ru-RU';
  const date = new Intl.DateTimeFormat(locale, {day:'numeric', month:'short', hour:'2-digit', minute:'2-digit'});
  const weekday = new Intl.DateTimeFormat(locale, {weekday:'short'});
  const latest = data.lastPlayedAt == null ? '—' : date.format(data.lastPlayedAt);
  const total = data.days.reduce((ms,day) => ms + day.playtimeMs, 0);
  const peak = Math.max(1, ...data.days.map(day => day.playtimeMs));
  const clock = row => `<span data-user-text ${row.active ? `data-elapsed="${row.playtimeMs}"` : ''}>${statDuration(row.playtimeMs)}</span>`;
  const names = new Map(state.instances.map(instance => [instance.id, instance]));
  const rows = data.instances.filter(row => names.has(row.id) && row.launches).sort((a,b) => b.playtimeMs-a.playtimeMs);
  return `<section class="panel stats-panel">
    <div class="panel-heading">${icon('chart-no-axes-column')}<h3>Статистика</h3></div>
    <div class="stats-summary">
      <div><span>Время в игре</span><strong>${clock(data)}</strong></div>
      <div><span>Запуски</span><strong>${data.launches}</strong></div>
      <div><span>Последний запуск</span><strong data-user-text>${escapeHtml(latest)}</strong></div>
    </div>
    <div class="week-heading"><strong>Последние 7 дней</strong>${clock({active:data.active,playtimeMs:total})}</div>
    <div class="stat-week" role="list">${data.days.map(day => {
      const label = weekday.format(new Date(day.date + 'T12:00:00'));
      const duration = day.playtimeMs ? statDuration(day.playtimeMs) : '—';
      return `<div role="listitem" class="stat-day" data-user-text>
        <span>${duration}</span><div><i style="height:${day.playtimeMs ? Math.max(4, 100 * day.playtimeMs / peak) : 0}%"></i></div><strong>${label}</strong>
      </div>`;
    }).join('')}</div>
    ${rows.length ? `<div class="stat-row stat-labels"><span>Сборка</span><span>Запуски</span><span>Время в игре</span></div>${rows.map(row => {
      const instance = names.get(row.id);
      return `<div class="stat-row"><strong>${cube(instance)}<span data-user-text>${escapeHtml(instance.name)}</span></strong><span>${row.launches}</span>${clock(row)}</div>`;
    }).join('')}` : ''}
    <p class="subtitle">${data.persistent === false ? 'Не удалось сохранить статистику. Она доступна до закрытия лаунчера.' : data.launches ? 'Время в нескольких окнах учитывается в общем итоге один раз.' : 'Статистика появится после первого запуска игры из этой версии лаунчера.'}</p>
  </section>`;
}
let statsRefreshing = false;
function updateStatistics() {
  if (currentPage !== 'settings' || !state?.statistics || document.hidden) return;
  const data = state.statistics;
  const delta = Math.max(0, Date.now() - data.asOf);
  for (const counter of document.querySelectorAll('[data-elapsed]')) {
    counter.textContent = statDuration(Number(counter.dataset.elapsed) + delta);
  }
  if (statsRefreshing || delta < 60000) return;
  statsRefreshing = true;
  window.atlas.getStatistics().then(next => {
    if (state.statistics !== data) return;
    state.statistics = next;
    const panel = document.getElementById('settings-statistics');
    if (panel) {
      panel.innerHTML = statisticsPanel();
      hydrateIcons();
      AtlasI18n.translateTree(panel, state.settings.language);
    }
  }).catch(console.error).finally(() => {statsRefreshing = false;});
}
document.addEventListener('input',event=>{
  if(event.target.id!=='instance-memory')return;
  const value=Number(event.target.value);
  event.target.style.setProperty('--memory-fill',`${(value-1)/31*100}%`);
  event.target.setAttribute('aria-valuetext',`${value} ${tr('ГБ')}`);
  document.getElementById('memory-value').value=`${value} ${tr('ГБ')}`;
});
document.addEventListener('change',async event=>{
  const element=event.target;
  if (element.dataset.setting) {
    const value=element.type==='checkbox'?(element.dataset.invert?!element.checked:element.checked):element.value;
    await invoke(()=>window.atlas.saveSettings({[element.dataset.setting]:value}));
  }
  if (element.id==='instance-memory') await invoke(()=>window.atlas.setInstanceMemory(state.selectedId,Number(element.value)*1024));
});
document.addEventListener('click',async event=>{
  const theme = event.target.closest('[data-theme-choice]')?.dataset.themeChoice;
  if (theme && theme !== state.settings.theme) {
    await invoke(() => window.atlas.saveSettings({theme}));
    document.querySelector(`[data-theme-choice="${theme}"]`)?.focus({preventScroll:true});
    return;
  }
  const target=event.target.closest('[data-action]'); if(!target)return;
  if(target.dataset.action==='set-accent')await invoke(()=>window.atlas.saveSettings({accentColor:target.dataset.accent}));
});
