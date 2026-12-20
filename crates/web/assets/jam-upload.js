// Hands in a jam game in 4 MB pieces. The host closes any request after five
// minutes, so a large file sent in one go never arrives on a slow connection.
// A piece that fails is sent again, and an interrupted upload picks up where it
// stopped, even after a reload. Without this script the form posts as usual.
(() => {
  const PIECE = 4 * 1024 * 1024;
  const MAX = 500 * 1024 * 1024;
  const pause = (ms) => new Promise((done) => setTimeout(done, ms));
  const mb = (n) => (n / 1048576).toFixed(n < 10485760 ? 1 : 0).replace('.', ',');
  const stop = (message) => Object.assign(new Error(message), { final: true });

  function send(method, url, body, onProgress) {
    return new Promise((done) => {
      const x = new XMLHttpRequest();
      x.open(method, url);
      x.timeout = 240000;
      if (onProgress) x.upload.onprogress = (e) => onProgress(e.loaded);
      x.onload = () => done({ status: x.status, text: x.responseText, url: x.responseURL });
      x.onerror = x.ontimeout = x.onabort = () => done({ status: 0, text: '', url: '' });
      x.send(body);
    });
  }

  // Tries again on a lost connection, a busy or restarting server.
  async function insist(call, say) {
    for (let n = 1; ; n += 1) {
      const r = await call();
      if (r.status !== 0 && r.status !== 408 && r.status !== 429 && (r.status < 500 || r.status === 507)) return r;
      if (n >= 30) throw stop('La connexion ne tient pas. Reclique sur « Rendre le jeu » : l\'envoi reprendra où il s\'est arrêté.');
      say('Connexion coupée, nouvel essai…');
      await pause(Math.min(1000 * n, 10000));
    }
  }

  const recall = (key) => { try { return localStorage.getItem(key); } catch { return null; } };
  const remember = (key, value) => {
    try { if (value) localStorage.setItem(key, value); else localStorage.removeItem(key); } catch { /* private mode */ }
  };

  async function upload(form, file, show) {
    const base = form.action.replace(/\/entry$/, '/uploads');
    const key = `envoi-jam:${base}:${file.name}:${file.size}:${file.lastModified}`;
    const part = (id, at) => `${base}/${id}?offset=${at}`;
    const refuse = (r) => stop(r.text && r.text.length < 300 ? r.text : 'L\'envoi a été refusé.');
    let id = recall(key);
    let at = 0;
    if (id) {
      const r = await insist(() => send('PUT', part(id, 0), new Blob([])), (m) => show(m, 0));
      if (r.status === 200) at = Number(r.text); else id = null;
    }
    if (!id || at > file.size) {
      const r = await insist(() => send('POST', `${base}?size=${file.size}`, null), (m) => show(m, 0));
      if (r.status !== 200) throw refuse(r);
      id = r.text;
      at = 0;
      remember(key, id);
    }
    while (at < file.size) {
      const from = at;
      const piece = file.slice(from, from + PIECE);
      const tell = (sent) => show(`Envoi : ${mb(from + sent)} / ${mb(file.size)} Mo. Garde cette page ouverte.`, (100 * (from + sent)) / file.size);
      tell(0);
      const r = await insist(() => send('PUT', part(id, from), piece, (n) => tell(Math.min(n, piece.size))), (m) => show(m, (100 * from) / file.size));
      if (r.status !== 200 && r.status !== 409) {
        if (r.status === 404) remember(key, null);
        throw refuse(r);
      }
      at = Number(r.text);
    }
    return { id, key };
  }

  async function handIn(form, file) {
    const button = form.querySelector('button[type=submit]');
    const text = form.querySelector('[data-envoi-etat]');
    const bar = form.querySelector('[data-envoi-barre]');
    const show = (message, percent) => {
      text.textContent = message;
      bar.hidden = percent === null;
      if (percent !== null) bar.value = percent;
    };
    const leaving = (e) => e.preventDefault();
    const data = new FormData(form);
    data.delete('file');
    form.dataset.enCours = '1';
    button.disabled = true;
    window.addEventListener('beforeunload', leaving);
    try {
      if (file.size > MAX) throw stop('Ce fichier dépasse 500 Mo. Mets ton jeu sur itch.io et rends le lien.');
      const { id, key } = await upload(form, file, show);
      data.set('upload', id);
      data.set('upload_name', file.name);
      data.set('upload_size', String(file.size));
      show('Enregistrement du jeu…', 100);
      const r = await insist(() => send('POST', form.action, data), (m) => show(m, 100));
      const page = new URL(r.url || form.action);
      const refused = page.searchParams.get('erreur');
      if (refused) throw stop(refused);
      if (page.searchParams.get('ok') !== 'rendu') throw stop('Le jeu n\'a pas été enregistré. Recharge la page et réessaie.');
      remember(key, null);
      window.removeEventListener('beforeunload', leaving);
      window.location.assign(page.href);
    } catch (e) {
      if (!e.final) console.error(e);
      show(e.final ? e.message : 'L\'envoi a échoué. Réessaie dans un instant.', null);
      window.removeEventListener('beforeunload', leaving);
      button.disabled = false;
      delete form.dataset.enCours;
    }
  }

  document.addEventListener('submit', (event) => {
    const form = event.target;
    if (!(form instanceof HTMLFormElement) || !form.hasAttribute('data-envoi')) return;
    if (form.dataset.enCours) { event.preventDefault(); return; }
    const file = form.querySelector('input[type=file]').files[0];
    if (!file || !file.size) return;
    event.preventDefault();
    handIn(form, file);
  }, true);
})();
