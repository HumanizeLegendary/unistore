(() => {
  'use strict';

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  const view = $('#view');
  const modalRoot = $('#modal');
  const lightbox = $('#lightbox');
  const toastEl = $('#toast');
  const searchInput = $('#search-input');
  const searchForm = $('#search-form');
  const headerbar = $('#headerbar');
  const electron = window.unistore && window.unistore.isElectron ? window.unistore : null;
  if (electron) document.body.classList.add('is-electron');

  const ICON_DOWNLOAD = '<svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M8 2.5v8m0 0 3-3m-3 3-3-3M3.2 12.6h9.6" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const ICON_TRASH = '<svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M3 4.3h10M6.3 4.3V3.1c0-.4.3-.7.7-.7h2c.4 0 .7.3.7.7v1.2M4.5 4.3l.5 8.4c0 .5.4.9.9.9h4.2c.5 0 .9-.4.9-.9l.5-8.4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const ICON_EXTERNAL = '<svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M9.5 2.5h4v4M13.5 2.5 7.8 8.2M12 9.5v3.2c0 .4-.3.8-.8.8H3.8c-.5 0-.8-.4-.8-.8V5.3c0-.5.3-.8.8-.8h3.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const ICON_INSTALLED = '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="m3.3 8.4 3 3 6.4-6.8" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>';

  const SOURCE_LABEL = { flatpak: 'Flathub', snap: 'Snap Store', apt: 'APT' };
  const SOURCE_SHORT = { flatpak: 'Flathub', snap: 'Snap', apt: 'APT' };
  const HERO_CHIPS = ['Python', 'Rust', 'Telegram', 'VS Code', 'Docker', 'Blender', 'GIMP', 'Godot'];

  const BROWSE_TITLES = {
    apps: ['Приложения', 'Популярное из Flathub и Snap Store'],
    dev: ['Разработка', 'IDE, редакторы, инструменты и пакеты для разработчика'],
    langs: ['Языки программирования', 'Компиляторы, интерпретаторы и среды разработки из APT'],
    games: ['Игры', 'Игры из Snap Store и Flathub'],
    packages: ['Пакеты и библиотеки', 'Популярные библиотеки и заголовочные файлы для сборки из APT'],
  };

  const state = {
    tab: 'home',
    lastTab: 'home',
    query: '',
    searchQuery: null,
    searchResults: [],
    searchErrors: {},
    filter: 'all',
    appsByKey: new Map(),
    activeJobs: new Map(),
    renderToken: 0,
    detailToken: 0,
    details: null,
  };

  // ---------- Утилиты ----------
  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
    }[c]));
  }

  function hue(str) {
    let h = 0;
    for (const ch of String(str || '?')) h = (h * 31 + ch.codePointAt(0)) % 360;
    return h;
  }

  function keyOf(app) {
    return app.source + ':' + app.package;
  }

  function plural(n, forms) {
    const n10 = n % 10;
    const n100 = n % 100;
    if (n10 === 1 && n100 !== 11) return forms[0];
    if (n10 >= 2 && n10 <= 4 && (n100 < 12 || n100 > 14)) return forms[1];
    return forms[2];
  }

  async function api(path, opts) {
    const res = await fetch(path, opts);
    let data = null;
    try { data = await res.json(); } catch (_) { /* ignore */ }
    if (!res.ok) throw new Error((data && data.error) || ('HTTP ' + res.status));
    return data;
  }

  function registerApps(apps) {
    for (const a of apps || []) {
      if (a && a.source && a.package) state.appsByKey.set(keyOf(a), a);
    }
  }

  let toastTimer = null;
  function toast(msg, type = '') {
    toastEl.textContent = msg;
    toastEl.className = 'toast show ' + type;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toastEl.className = 'toast'; }, 3800);
  }

  // ---------- Разметка ----------
  function iconHtml(app, cls = 'icon') {
    const letter = esc((app.name || app.package || '?').trim().charAt(0).toUpperCase() || '?');
    const h = hue(app.name || app.package);
    if (app.icon) {
      const logo = app.source === 'apt' ? ' apt-logo' : '';
      return `<span class="${cls} has-img${logo}" style="--hue:${h}">` +
        `<img src="${esc(app.icon)}" alt="" loading="lazy" referrerpolicy="no-referrer" ` +
        `onerror="this.closest('.${cls}').classList.remove('has-img');this.remove()">` +
        `<span class="fallback">${letter}</span></span>`;
    }
    return `<span class="${cls}" style="--hue:${h}"><span class="fallback">${letter}</span></span>`;
  }

  function versionBadge(app, maxLen) {
    if (!app.version || app.version.length > maxLen) return '';
    return `<span class="badge ver">v${esc(app.version)}</span>`;
  }

  function licenseBadge(app) {
    return app.license
      ? `<span class="badge lic" title="Лицензия: ${esc(app.license)}">${esc(app.license)}</span>`
      : `<span class="badge lic muted" title="Лицензия не указана в источнике">лицензия не указана</span>`;
  }

  function cardHtml(app) {
    const shots = (app.screenshots || []).slice(0, 3);
    const key = keyOf(app);
    return `
    <article class="card" data-key="${esc(key)}" tabindex="0" role="button" aria-label="${esc(app.name)}">
      <div class="card-top">
        ${iconHtml(app)}
        <div class="card-body">
          <div class="card-head">
            <h3 class="card-title">${esc(app.name)}</h3>
            ${app.installed ? `<span class="badge installed">${ICON_INSTALLED}Установлено</span>` : ''}
          </div>
          <p class="card-summary">${esc(app.summary || 'Без описания')}</p>
          <div class="card-meta">
            <span class="badge src ${esc(app.source)}">${esc(SOURCE_SHORT[app.source] || app.source)}</span>
            ${licenseBadge(app)}
            ${versionBadge(app, 18)}
          </div>
        </div>
      </div>
      ${shots.length ? `<div class="card-shots">${shots.map((u) =>
        `<img src="${esc(u)}" alt="" loading="lazy" referrerpolicy="no-referrer">`).join('')}</div>` : ''}
      <div class="card-actions">
        ${app.installed
          ? `<button class="btn ghost danger" data-act="remove" type="button">${ICON_TRASH}<span>Удалить</span></button>`
          : `<button class="btn primary" data-act="install" type="button">${ICON_DOWNLOAD}<span>Установить</span></button>`}
      </div>
    </article>`;
  }

  function gridHtml(apps) {
    return `<div class="grid">${apps.map(cardHtml).join('')}</div>`;
  }

  function skeletonCards(n = 9) {
    const one = `
      <div class="card sk-card" aria-hidden="true">
        <div class="card-top">
          <div class="sk sk-icon"></div>
          <div class="card-body">
            <div class="sk sk-line w60"></div>
            <div class="sk sk-line w90"></div>
            <div class="sk sk-line w40"></div>
          </div>
        </div>
      </div>`;
    return `<div class="grid">${one.repeat(n)}</div>`;
  }

  function pageHead(title, sub) {
    return `<div class="page-head"><h2>${esc(title)}</h2><p class="section-sub">${esc(sub)}</p></div>`;
  }

  function emptyBlock(title, text) {
    return `<div class="empty"><h3>${esc(title)}</h3><p>${esc(text)}</p></div>`;
  }

  function errorBlock(text) {
    return `<div class="errors-box big">${esc(text)}</div>`;
  }

  function sectionHtml(titleHtml, subtitle, apps, tab, compact = false) {
    if (!apps || !apps.length) return '';
    return `
    <section class="section">
      <div class="section-head">
        <div>
          <h2>${titleHtml}</h2>
          <p class="section-sub">${esc(subtitle)}</p>
        </div>
        ${tab ? `<button class="more" type="button" data-goto="${esc(tab)}">Смотреть все →</button>` : ''}
      </div>
      <div class="grid ${compact ? 'compact' : ''}">${apps.map(cardHtml).join('')}</div>
    </section>`;
  }

  function homeHtml(data) {
    const chips = HERO_CHIPS.map((c) =>
      `<button class="chip" type="button" data-q="${esc(c)}">${esc(c)}</button>`).join('');
    return `
    <section class="hero">
      <h1>Приложения Linux — в одном месте</h1>
      <p>Flathub, Snap Store и APT в одном окне: находите приложения, языки программирования и пакеты,
         смотрите иконки, скриншоты и лицензии и устанавливайте в один клик.</p>
      <div class="chips">${chips}</div>
    </section>
    ${sectionHtml('Популярное во Flathub', 'Приложения из каталога Flathub с иконками, скриншотами и лицензиями', data.popular, 'apps')}
    ${sectionHtml('Из Snap Store', 'Приложения, упакованные в snap', data.snap_picks, 'apps')}
    ${sectionHtml(`Языки программирования <span class="count">${Number(data.langs_total) || (data.langs || []).length}</span>`,
      'Компиляторы и среды разработки из APT — установите язык в один клик', data.langs, 'langs', true)}
    ${sectionHtml('Игры', 'Игры из Snap Store и Flathub', data.games, 'games')}`;
  }

  function homeSkeleton() {
    return `
    <section class="hero hero-sk">
      <div class="sk sk-line w40" style="height:28px;margin-top:0"></div>
      <div class="sk sk-line w70"></div>
      <div class="sk sk-line w30"></div>
    </section>
    <div class="section-head" style="margin-top:28px"><div class="sk sk-line w30" style="margin-top:0"></div></div>
    ${skeletonCards(8)}`;
  }

  function searchSkeleton(q) {
    return `
    <div class="results-head">
      <div>
        <h2>Поиск: «${esc(q)}»</h2>
        <p class="section-sub">Опрашиваем Flathub, Snap Store и APT…</p>
      </div>
    </div>
    ${skeletonCards(9)}`;
  }

  function filterChip(src, label, active) {
    return `<button class="fchip ${src === active ? 'active' : ''}" type="button" data-filter="${esc(src)}">${esc(label)}</button>`;
  }

  function searchHtml(q) {
    const results = state.searchResults || [];
    const errors = state.searchErrors || {};
    const counts = { all: results.length, flatpak: 0, snap: 0, apt: 0 };
    for (const a of results) counts[a.source] = (counts[a.source] || 0) + 1;

    let filter = state.filter;
    if (filter !== 'all' && !counts[filter]) filter = 'all';
    const shown = filter === 'all' ? results : results.filter((a) => a.source === filter);
    const errKeys = Object.keys(errors);
    const minus = (src) => (errors[src] ? ' ⚠' : '');

    return `
    <div class="results-head">
      <div>
        <h2>Результаты поиска: «${esc(q)}»</h2>
        <p class="section-sub">Найдено ${results.length} ${plural(results.length, ['объект', 'объекта', 'объектов'])} в Flathub, Snap Store и APT</p>
      </div>
      <div class="filter-chips">
        ${filterChip('all', `Все · ${counts.all}`, filter)}
        ${filterChip('flatpak', `Flathub · ${counts.flatpak}${minus('flatpak')}`, filter)}
        ${filterChip('snap', `Snap · ${counts.snap}${minus('snap')}`, filter)}
        ${filterChip('apt', `APT · ${counts.apt}${minus('apt')}`, filter)}
      </div>
    </div>
    ${errKeys.length ? `<div class="errors-box">Часть источников недоступна: ${
      errKeys.map((k) => `${esc(SOURCE_LABEL[k] || k)} — ${esc(errors[k])}`).join('; ')
    }</div>` : ''}
    ${shown.length
      ? gridHtml(shown)
      : emptyBlock('Ничего не найдено', 'Попробуйте изменить запрос, проверить раскладку клавиатуры или выбрать другой раздел.')}`;
  }

  // ---------- Рендер вкладок ----------
  async function renderCurrent() {
    const token = ++state.renderToken;
    const tab = state.tab;

    if (tab === 'search') {
      const q = state.query;
      if (state.searchQuery !== q) {
        view.innerHTML = searchSkeleton(q);
        try {
          const data = await api('/api/search?q=' + encodeURIComponent(q));
          if (token !== state.renderToken) return;
          state.searchQuery = q;
          state.searchResults = data.results || [];
          state.searchErrors = data.errors || {};
        } catch (e) {
          if (token !== state.renderToken) return;
          view.innerHTML = errorBlock('Поиск не удался: ' + e.message);
          return;
        }
      }
      if (token !== state.renderToken) return;
      registerApps(state.searchResults);
      view.innerHTML = searchHtml(q);
      return;
    }

    if (tab === 'home') {
      view.innerHTML = homeSkeleton();
      try {
        const data = await api('/api/home');
        if (token !== state.renderToken) return;
        registerApps([...(data.popular || []), ...(data.snap_picks || []),
          ...(data.games || []), ...(data.langs || [])]);
        view.innerHTML = homeHtml(data);
      } catch (e) {
        if (token !== state.renderToken) return;
        view.innerHTML = errorBlock('Не удалось загрузить подборки: ' + e.message);
      }
      return;
    }

    if (tab === 'installed') {
      view.innerHTML = pageHead('Установлено', 'Приложения Snap и Flatpak, установленные в системе') + skeletonCards(6);
      try {
        const data = await api('/api/installed');
        if (token !== state.renderToken) return;
        const apps = data.results || [];
        registerApps(apps);
        view.innerHTML = pageHead('Установлено', 'Приложения Snap и Flatpak, установленные в системе') +
          (apps.length
            ? gridHtml(apps)
            : emptyBlock('Пока ничего не установлено', 'Установите приложение из каталога — оно появится в этом списке.'));
      } catch (e) {
        if (token !== state.renderToken) return;
        view.innerHTML = errorBlock('Не удалось получить список установленных: ' + e.message);
      }
      return;
    }

    const [title, sub] = BROWSE_TITLES[tab] || ['', ''];
    view.innerHTML = pageHead(title, sub) + skeletonCards(9);
    try {
      const data = await api('/api/browse?tab=' + encodeURIComponent(tab));
      if (token !== state.renderToken) return;
      const apps = data.results || [];
      registerApps(apps);
      view.innerHTML = pageHead(title, sub) +
        (apps.length ? gridHtml(apps) : emptyBlock('Пусто', 'В этом разделе пока нет доступных объектов.'));
    } catch (e) {
      if (token !== state.renderToken) return;
      view.innerHTML = errorBlock('Не удалось загрузить раздел: ' + e.message);
    }
  }

  function setActiveTab(tab) {
    $$('.tab').forEach((b) => b.classList.toggle('active', b.dataset.tab === tab));
  }

  function goTab(tab) {
    state.tab = tab;
    if (tab !== 'search') {
      state.lastTab = tab;
      state.filter = 'all';
      state.query = '';
      searchInput.value = '';
    }
    setActiveTab(tab);
    renderCurrent();
    view.scrollTo({ top: 0 });
  }

  function triggerSearch(q) {
    q = String(q || '').trim();
    if (!q) return;
    if (state.tab !== 'search') state.lastTab = state.tab;
    state.tab = 'search';
    state.query = q;
    state.filter = 'all';
    if (state.searchQuery !== q) state.searchQuery = null;
    setActiveTab(null);
    view.scrollTo({ top: 0 });
    renderCurrent();
  }

  // ---------- Детали (модальное окно) ----------
  function commandFor(app) {
    if (app.source === 'flatpak') return 'flatpak install flathub ' + app.package;
    if (app.source === 'snap') return 'sudo snap install ' + app.package;
    return 'sudo apt install ' + app.package;
  }

  function detailHtml(d, loading) {
    const app = d.app;
    const shots = d.shots || [];
    const busy = d.jobId && !d.jobDone;
    const cur = shots.length ? (shots[d.idx] || shots[0]) : null;

    let shotsHtml = '';
    if (shots.length) {
      shotsHtml = `
        <div class="detail-section-title">Скриншоты · ${shots.length}</div>
        <div class="shots-viewer">
          <img src="${esc(cur)}" alt="Скриншот ${d.idx + 1}" data-shot-view="1" referrerpolicy="no-referrer">
          ${shots.length > 1 ? `
            <button class="shots-nav prev" type="button" data-shot="-1" aria-label="Предыдущий скриншот">‹</button>
            <button class="shots-nav next" type="button" data-shot="1" aria-label="Следующий скриншот">›</button>` : ''}
          <span class="shots-counter">${d.idx + 1} / ${shots.length}</span>
        </div>
        ${shots.length > 1 ? `<div class="shots-thumbs">${shots.map((u, i) =>
          `<img src="${esc(u)}" alt="" loading="lazy" referrerpolicy="no-referrer" data-shot-idx="${i}" class="${i === d.idx ? 'active' : ''}">`).join('')}</div>` : ''}`;
    } else if (loading) {
      shotsHtml = `<div class="detail-section-title">Скриншоты</div><div class="sk sk-shots"></div>`;
    } else {
      shotsHtml = `<div class="detail-section-title">Скриншоты</div>
        <div class="detail-empty-shots">Скриншотов нет${app.source === 'apt' ? ' — APT не предоставляет изображения' : ''}</div>`;
    }

    return `
    <div class="modal-backdrop" data-close="1"></div>
    <div class="modal-panel" role="document">
      <button class="modal-close" type="button" data-close="1" aria-label="Закрыть">✕</button>

      <div class="detail-head">
        ${iconHtml(app, 'detail-icon')}
        <div class="detail-head-text">
          <h2 class="detail-title">${esc(app.name)}</h2>
          <div class="detail-sub">${esc(app.summary || '')}</div>
          <div class="detail-badges">
            <span class="badge src ${esc(app.source)}">${esc(SOURCE_LABEL[app.source] || app.source)}</span>
            ${app.installed ? `<span class="badge installed">${ICON_INSTALLED}Установлено</span>` : ''}
            ${app.developer ? `<span class="badge">${esc(app.developer)}</span>` : ''}
            ${app.version && app.version.length <= 28 ? `<span class="badge">версия ${esc(app.version)}</span>` : ''}
          </div>
        </div>
      </div>

      <div class="detail-actions">
        ${app.installed
          ? `<button class="btn ghost danger" type="button" data-modal-act="remove" ${busy ? 'disabled' : ''}>${ICON_TRASH}<span>Удалить</span></button>`
          : `<button class="btn primary" type="button" data-modal-act="install" ${busy ? 'disabled' : ''}>${ICON_DOWNLOAD}<span>Установить</span></button>`}
        ${app.homepage ? `<a class="btn" href="${esc(app.homepage)}" target="_blank" rel="noopener noreferrer">${ICON_EXTERNAL}<span>Открыть сайт</span></a>` : ''}
        <code class="pkg-id" title="Команда для терминала">${esc(commandFor(app))}</code>
      </div>

      ${d.error ? `<div class="errors-box">Не удалось загрузить полные данные: ${esc(d.error)}</div>` : ''}

      <div class="detail-info">
        <span><b>Лицензия:</b> ${app.license ? esc(app.license) : 'не указана в источнике'}</span>
        <span><b>Источник:</b> ${esc(SOURCE_LABEL[app.source] || app.source)}</span>
      </div>

      ${shotsHtml}

      ${app.description ? `
        <div class="detail-section-title">Описание</div>
        <div class="detail-desc">${esc(app.description)}</div>` : ''}

      ${d.jobId ? `
        <div class="job-box">
          <div class="job-status">${busy
            ? `<span class="spinner"></span> ${esc(d.jobLabel || 'Выполняется…')}`
            : (d.jobOk ? '✓ Операция завершена' : '✗ Операция завершилась с ошибкой')}</div>
          ${busy ? `
            <div class="job-progress">
              <div class="job-progress-bar" style="width: ${Number(d.progress || 0)}%"></div>
            </div>
            <div class="job-progress-text">${Number(d.progress || 0)}%</div>
          ` : ''}
          <pre class="job-log">${esc((d.log || []).join('\n'))}</pre>
          ${!d.jobDone && app.source !== 'flatpak'
            ? '<div class="job-note">Для snap и apt может потребоваться пароль администратора в системном окне.</div>' : ''}
        </div>` : ''}
    </div>`;
  }

  function refreshDetail(keepScroll) {
    const d = state.details;
    if (!d) return;
    const panel = modalRoot.querySelector('.modal-panel');
    const prevScroll = keepScroll && panel ? panel.scrollTop : 0;
    modalRoot.innerHTML = detailHtml(d, false);
    const newPanel = modalRoot.querySelector('.modal-panel');
    if (newPanel && keepScroll) newPanel.scrollTop = prevScroll;
    const logEl = modalRoot.querySelector('.job-log');
    if (logEl) logEl.scrollTop = logEl.scrollHeight;
  }

  async function openDetails(app) {
    const token = ++state.detailToken;
    const d = {
      app,
      shots: [...(app.screenshots || [])],
      idx: 0,
      jobId: null,
      jobLabel: null,
      jobDone: false,
      jobOk: false,
      progress: 0,
      log: [],
      error: null,
    };
    const active = state.activeJobs.get(keyOf(app));
    if (active) {
      d.jobId = active.jobId;
      d.jobLabel = active.label;
      d.log = [];
    }
    state.details = d;
    modalRoot.classList.remove('hidden');
    document.body.style.overflow = 'hidden';
    modalRoot.innerHTML = detailHtml(d, true);

    try {
      const full = await api(`/api/details?source=${encodeURIComponent(app.source)}&id=${encodeURIComponent(app.package)}`);
      if (token !== state.detailToken || state.details !== d) return;
      Object.assign(app, full);
      const shots = (full.screenshots && full.screenshots.length) ? full.screenshots : d.shots;
      d.shots = shots;
      d.idx = 0;
      d.error = null;
      refreshDetail(true);
      // карточки в списке тоже получают свежие скриншоты/описание
      renderCurrent();
    } catch (e) {
      if (token !== state.detailToken || state.details !== d) return;
      d.error = e.message;
      refreshDetail(true);
    }
  }

  function closeModal() {
    if (modalRoot.classList.contains('hidden')) return;
    state.detailToken++;
    state.details = null;
    modalRoot.classList.add('hidden');
    modalRoot.innerHTML = '';
    document.body.style.overflow = '';
    closeLightbox();
  }

  function setShot(idx) {
    const d = state.details;
    if (!d || !d.shots.length) return;
    d.idx = ((idx % d.shots.length) + d.shots.length) % d.shots.length;
    const viewer = modalRoot.querySelector('[data-shot-view]');
    if (viewer) viewer.src = d.shots[d.idx];
    const counter = modalRoot.querySelector('.shots-counter');
    if (counter) counter.textContent = `${d.idx + 1} / ${d.shots.length}`;
    $$('[data-shot-idx]', modalRoot).forEach((el) => {
      el.classList.toggle('active', Number(el.dataset.shotIdx) === d.idx);
    });
    if (!lightbox.classList.contains('hidden')) renderLightbox();
  }

  function openLightbox() {
    const d = state.details;
    if (!d || !d.shots.length) return;
    lightbox.classList.remove('hidden');
    renderLightbox();
  }

  function closeLightbox() {
    lightbox.classList.add('hidden');
    lightbox.innerHTML = '';
  }

  function renderLightbox() {
    const d = state.details;
    if (!d) return;
    const shots = d.shots;
    lightbox.innerHTML = `
      <button class="lb-close" type="button" data-lb-close="1" aria-label="Закрыть">✕</button>
      ${shots.length > 1 ? '<button class="lb-nav prev" type="button" data-lb="-1" aria-label="Предыдущий">‹</button>' : ''}
      <img src="${esc(shots[d.idx])}" alt="Скриншот ${d.idx + 1}" referrerpolicy="no-referrer">
      ${shots.length > 1 ? '<button class="lb-nav next" type="button" data-lb="1" aria-label="Следующий">›</button>' : ''}
      <div class="lb-counter">${d.idx + 1} / ${shots.length}</div>`;
  }

  // ---------- Установка и удаление ----------
  async function startInstall(app, btn) {
    if (btn) btn.disabled = true;
    try {
      const res = await api('/api/install', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ source: app.source, id: app.package }),
      });
      const d = state.details;
      if (d && d.app === app) {
        d.jobId = res.job;
        d.jobLabel = res.label;
        d.jobDone = false;
        d.jobOk = false;
        d.log = [];
        refreshDetail(true);
      }
      state.activeJobs.set(keyOf(app), { jobId: res.job, label: res.label });
      toast('Установка запущена: ' + app.name);
      pollJob(res.job, app, res.label);
    } catch (e) {
      if (btn) btn.disabled = false;
      toast('Не удалось запустить установку: ' + e.message, 'err');
    }
  }

  async function startRemove(app, btn) {
    if (btn) btn.disabled = true;
    try {
      const res = await api('/api/remove', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ source: app.source, id: app.package }),
      });
      const d = state.details;
      if (d && d.app === app) {
        d.jobId = res.job;
        d.jobLabel = res.label;
        d.jobDone = false;
        d.jobOk = false;
        d.log = [];
        refreshDetail(true);
      }
      state.activeJobs.set(keyOf(app), { jobId: res.job, label: res.label });
      toast('Удаление запущено: ' + app.name);
      pollJob(res.job, app, res.label);
    } catch (e) {
      if (btn) btn.disabled = false;
      toast('Не удалось запустить удаление: ' + e.message, 'err');
    }
  }

  function updateJobDom(d) {
    const box = modalRoot.querySelector('.job-box');
    if (!box) return;
    const logEl = box.querySelector('.job-log');
    if (logEl) {
      logEl.textContent = (d.log || []).join('\n');
      logEl.scrollTop = logEl.scrollHeight;
    }
    const st = box.querySelector('.job-status');
    if (st) {
      if (d.jobDone) {
        st.textContent = d.jobOk ? '✓ Операция завершена' : '✗ Операция завершилась с ошибкой';
      } else {
        st.innerHTML = `<span class="spinner"></span> ${esc(d.jobLabel || 'Выполняется…')}`;
      }
    }
    const bar = box.querySelector('.job-progress-bar');
    const txt = box.querySelector('.job-progress-text');
    const pct = Number(d.progress || 0);
    if (bar) bar.style.width = pct + '%';
    if (txt) txt.textContent = pct + '%';
    if (d.jobDone) {
      const note = box.querySelector('.job-note');
      if (note) note.remove();
    }
  }

  async function pollJob(jobId, app, fallbackLabel) {
    const k = keyOf(app);
    for (;;) {
      let j;
      try {
        j = await api('/api/job/' + encodeURIComponent(jobId));
      } catch (_) {
        await sleep(1000);
        continue;
      }
      const d = state.details;
      if (d && d.jobId === jobId) {
        d.log = j.log || [];
        d.jobDone = !!j.done;
        d.jobOk = !!j.success;
        d.jobLabel = j.label || d.jobLabel;
        d.progress = j.progress || 0;
        updateJobDom(d);
      }
      if (j.done) {
        state.activeJobs.delete(k);
        const label = j.label || fallbackLabel || '';
        const wasRemove = label.startsWith('Удаление');
        if (j.success) {
          app.installed = !wasRemove;
          toast((wasRemove ? 'Удалено: ' : 'Установлено: ') + app.name, 'ok');
        } else {
          toast('Операция не выполнена: ' + app.name + ' — подробности в журнале', 'err');
        }
        if (state.details && state.details.app === app) refreshDetail(true);
        await renderCurrent();
        return;
      }
      await sleep(700);
    }
  }

  // ---------- События ----------
  view.addEventListener('click', (e) => {
    const qBtn = e.target.closest('[data-q]');
    if (qBtn) {
      searchInput.value = qBtn.dataset.q;
      triggerSearch(qBtn.dataset.q);
      return;
    }
    const filterBtn = e.target.closest('[data-filter]');
    if (filterBtn) {
      state.filter = filterBtn.dataset.filter;
      view.innerHTML = searchHtml(state.query);
      return;
    }
    const goto = e.target.closest('[data-goto]');
    if (goto) {
      goTab(goto.dataset.goto);
      return;
    }
    const act = e.target.closest('[data-act]');
    const card = e.target.closest('.card');
    if (!card) return;
    const app = state.appsByKey.get(card.dataset.key);
    if (!app) return;
    if (act) {
      e.stopPropagation();
      if (act.dataset.act === 'install') startInstall(app, act);
      else startRemove(app, act);
      return;
    }
    openDetails(app);
  });

  view.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    const card = e.target.closest('.card');
    if (!card || e.target.closest('[data-act]')) return;
    const app = state.appsByKey.get(card.dataset.key);
    if (!app) return;
    e.preventDefault();
    openDetails(app);
  });

  modalRoot.addEventListener('click', (e) => {
    const d = state.details;
    if (e.target.closest('[data-close]')) {
      closeModal();
      return;
    }
    if (!d) return;
    const act = e.target.closest('[data-modal-act]');
    if (act) {
      if (act.dataset.modalAct === 'install') startInstall(d.app, act);
      else startRemove(d.app, act);
      return;
    }
    const nav = e.target.closest('[data-shot]');
    if (nav) {
      setShot(d.idx + Number(nav.dataset.shot));
      return;
    }
    const th = e.target.closest('[data-shot-idx]');
    if (th) {
      setShot(Number(th.dataset.shotIdx));
      return;
    }
    if (e.target.closest('[data-shot-view]')) openLightbox();
  });

  lightbox.addEventListener('click', (e) => {
    if (e.target.closest('[data-lb-close]') || e.target === lightbox) {
      closeLightbox();
      return;
    }
    const nav = e.target.closest('[data-lb]');
    if (nav && state.details) {
      setShot(state.details.idx + Number(nav.dataset.lb));
    }
  });

  document.addEventListener('keydown', (e) => {
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (mod && !e.altKey && (key === 'f' || key === 'k')) {
      e.preventDefault();
      searchInput.focus();
      searchInput.select();
      return;
    }
    if (electron && mod && !e.altKey && key === 'q') {
      e.preventDefault();
      electron.close();
      return;
    }
    const lbOpen = !lightbox.classList.contains('hidden');
    if (e.key === 'Escape') {
      if (lbOpen) closeLightbox();
      else closeModal();
      return;
    }
    if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && state.details && state.details.shots.length > 1) {
      if (document.activeElement === searchInput) return;
      e.preventDefault();
      setShot(state.details.idx + (e.key === 'ArrowLeft' ? -1 : 1));
    }
  });

  $$('.tab').forEach((btn) => {
    btn.addEventListener('click', () => goTab(btn.dataset.tab));
  });

  const brand = $('#brand-link');
  if (brand) {
    brand.addEventListener('click', (e) => {
      e.preventDefault();
      goTab('home');
    });
  }

  let searchTimer = null;
  function scheduleSearch(delay = 360) {
    clearTimeout(searchTimer);
    const q = searchInput.value.trim();
    searchTimer = setTimeout(() => {
      if (q) {
        triggerSearch(q);
      } else if (state.tab === 'search') {
        goTab(state.lastTab || 'home');
      }
    }, delay);
  }

  searchInput.addEventListener('input', () => scheduleSearch());
  searchInput.addEventListener('focus', () => {
    // при фокусе на вкладке поиска ничего не делаем; запрос уйдёт по вводу
  });
  searchForm.addEventListener('submit', (e) => {
    e.preventDefault();
    clearTimeout(searchTimer);
    triggerSearch(searchInput.value);
  });

  async function loadHealth() {
    try {
      const h = await api('/api/health');
      const items = [
        ['Flathub', !!(h.flatpak && h.flatpak.available && h.flatpak.flathub),
          h.flatpak && h.flatpak.available && !h.flatpak.flathub ? 'flatpak есть, но remote flathub не подключён' : ''],
        ['Snap Store', !!(h.snap && h.snap.available), h.snap && h.snap.version ? '' : 'snapd не найден'],
        ['APT', !!(h.apt && h.apt.available), h.apt && h.apt.version ? '' : 'apt не найден'],
      ];
      $('#source-status').innerHTML = items.map(([name, ok, why]) =>
        `<span class="src-pill ${ok ? 'ok' : 'bad'}" title="${esc(why || (ok ? 'доступен' : 'недоступен'))}">${esc(name)}</span>`
      ).join('');
    } catch (_) {
      $('#source-status').innerHTML = '<span class="src-pill bad">источники недоступны</span>';
    }
  }

  function initElectronWindow() {
    if (!electron) return;
    $$('[data-win]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const act = btn.dataset.win;
        if (act === 'min') electron.minimize();
        else if (act === 'max') electron.toggleMaximize();
        else if (act === 'close') electron.close();
      });
    });
    const maxBtn = $('[data-win="max"]');
    const applyMaximized = (maximized) => {
      document.body.classList.toggle('window-maximized', !!maximized);
      if (maxBtn) {
        const label = maximized ? 'Восстановить' : 'Развернуть';
        maxBtn.title = label;
        maxBtn.setAttribute('aria-label', label + ' окно');
      }
    };
    if (typeof electron.onMaximizeChange === 'function') electron.onMaximizeChange(applyMaximized);
    if (typeof electron.isMaximized === 'function') {
      Promise.resolve(electron.isMaximized()).then(applyMaximized).catch(() => {});
    }
    if (headerbar) {
      headerbar.addEventListener('dblclick', (e) => {
        if (e.target.closest('button, a, input, form')) return;
        electron.toggleMaximize();
      });
    }
  }

  initElectronWindow();
  setActiveTab('home');
  renderCurrent();
  loadHealth();
})();
