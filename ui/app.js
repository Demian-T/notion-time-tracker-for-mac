(() => {
  "use strict";

  const FIELDS = [
    { key: "title", label: "Titre", base: "time" },
    { key: "project", label: "Projet", base: "time" },
    { key: "start", label: "Début", base: "time" },
    { key: "end", label: "Fin", base: "time" },
    { key: "member", label: "Personne", base: "time" },
    { key: "entryId", label: "Identifiant d'entrée", base: "time" },
    { key: "projectTitle", label: "Titre", base: "projects" },
    { key: "projectStatus", label: "Statut", base: "projects" },
    { key: "doneStatus", label: "Statut des projets terminés", base: "projects" },
  ];
  const DEFAULT_FIELDS = {
    title: "Name",
    project: "Projects",
    start: "Start Time",
    end: "End Time",
    member: "Team Member",
    entryId: "Entry ID",
    projectTitle: "Name",
    projectStatus: "Status",
    doneStatus: "Complete",
  };
  const NB = "\u00a0";
  const ICONS = {
    ok: '<svg class="ico" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5 6.5 11.5 12.5 4.5"/></svg>',
    fail: '<svg class="ico" viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7"/></svg>',
    wait: '<svg class="ico" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.5"/><path d="M8 5v3l2 1.5"/></svg>',
    remove: '<svg class="ico" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6"/><path d="M5.5 8h5"/></svg>',
    chevrons: '<svg class="chevrons" viewBox="0 0 8 13" aria-hidden="true"><path d="M1 5 4 2 7 5M1 8 4 11 7 8"/></svg>',
  };

  const $ = (id) => document.getElementById(id);
  const app = $("app");
  const timerView = $("timer-view");
  const settingsView = $("settings-view");
  const whoBox = $("who");
  const clock = $("clock");
  const primary = $("primary");
  const select = $("project");
  const statusEl = $("status");
  const retry = $("retry");
  const notionLink = $("notion");
  const notice = $("notice");
  const noticeText = $("notice-text");
  const noticeAction = $("notice-action");
  const checksEl = $("checks");
  const peopleBox = $("people");
  const closeSettingsButton = $("close-settings");
  const saveButton = $("save");
  const testButton = $("test");

  const tauri = window.__TAURI__;
  const invoke = (command, args) => tauri.core.invoke(command, args);

  let state = null;
  let screen = "timer";
  let dirty = false;
  let checking = false;
  let loading = false;
  let whoShape = "";
  let shownProjects = null;
  let clockShape = "";
  let flashText = "";
  let flashSeen = "";
  let flashUntil = 0;
  let openedSettings = false;
  const reduceMotion = window.matchMedia ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;

  const pad = (n) => String(n).padStart(2, "0");
  function clockText(ms) {
    const t = Math.max(0, Math.floor(ms / 1000));
    return `${Math.floor(t / 3600)}:${pad(Math.floor((t % 3600) / 60))}:${pad(t % 60)}`;
  }
  function hm(ms) {
    const d = new Date(ms);
    return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }
  function spoken(ms) {
    const min = Math.floor(ms / 60000);
    const h = Math.floor(min / 60);
    const m = min % 60;
    const minutes = `${m} minute${m > 1 ? "s" : ""}`;
    return h ? `${h} heure${h > 1 ? "s" : ""} ${minutes}` : minutes;
  }
  function pendingText(n) {
    return n === 1 ? "1 entrée en attente" : `${n} entrées en attente`;
  }
  function capital(s) {
    return s ? s.charAt(0).toUpperCase() + s.slice(1) : "";
  }

  function apply(view) {
    state = view;
    if (view.flash && view.flash !== flashSeen) {
      flashSeen = view.flash;
      flashText = view.flash;
      flashUntil = Date.now() + (view.flash.startsWith("Tâche close") ? 20000 : 6000);
    }
    if (view.focus === "who") focusWho();
    if (view.focus === "project") select.focus();
    render();
    if (!openedSettings && view && !view.configured) {
      openedSettings = true;
      openSettings();
    }
  }

  function fitClock() {
    clock.style.fontSize = "";
    if (!clock.clientWidth) return;
    const need = Array.from(clock.children).reduce((w, node) => w + node.getBoundingClientRect().width, 0);
    const room = clock.clientWidth;
    if (need > room) clock.style.fontSize = Math.floor(48 * room / need) + "px";
  }
  function drawClock(text) {
    const shape = text.replace(/\d/g, "0");
    if (shape !== clockShape) {
      clockShape = shape;
      clock.replaceChildren(...Array.from(text, (ch) => {
        const slot = document.createElement("span");
        slot.className = ch === ":" ? "sep" : "slot";
        slot.setAttribute("aria-hidden", "true");
        slot.dataset.ch = ch;
        slot.append(Object.assign(document.createElement("span"), { textContent: ch }));
        return slot;
      }));
      fitClock();
      return;
    }
    const still = (reduceMotion && reduceMotion.matches) || document.visibilityState !== "visible";
    Array.from(text).forEach((ch, index) => {
      const slot = clock.children[index];
      if (!slot || slot.dataset.ch === ch) return;
      slot.dataset.ch = ch;
      const face = Object.assign(document.createElement("span"), { textContent: ch });
      if (still) {
        slot.replaceChildren(face);
        return;
      }
      for (const old of slot.querySelectorAll(".out")) old.remove();
      const current = slot.lastElementChild;
      if (current) {
        current.className = "out";
        current.addEventListener("animationend", () => current.remove(), { once: true });
      }
      face.className = "in";
      slot.append(face);
    });
  }
  function paintClock() {
    if (!state) return;
    const open = state.open;
    const now = Date.now();
    const text = open ? clockText(now - open.startMs) : "0:00:00";
    if (clock.dataset.time !== text) {
      clock.dataset.time = text;
      clock.setAttribute("aria-label", text);
      clock.title = open ? `Débuté à ${hm(open.startMs)}` : "";
      drawClock(text);
    }
    app.setAttribute("aria-label", open
      ? `Minuteur en cours, projet ${open.projectName}, ${spoken(now - open.startMs)}`
      : "Minuteur arrêté");
  }

  function buildWho() {
    const people = state.config.people || [];
    const shape = JSON.stringify(people);
    if (shape === whoShape) return;
    whoShape = shape;
    whoBox.replaceChildren();
    if (people.length <= 3) {
      whoBox.className = "segmented";
      whoBox.setAttribute("role", "radiogroup");
      whoBox.setAttribute("aria-labelledby", "who-label");
      people.forEach((person, index) => {
        const label = document.createElement("label");
        const input = Object.assign(document.createElement("input"), {
          type: "radio", name: "who", id: "who-" + index, value: person.id,
        });
        const text = document.createElement("span");
        text.textContent = person.name;
        input.addEventListener("change", () => invoke("choose_who", { id: person.id }).then(apply));
        label.append(input, text);
        whoBox.append(label);
      });
    } else {
      whoBox.className = "popup";
      whoBox.removeAttribute("role");
      whoBox.removeAttribute("aria-labelledby");
      const menu = document.createElement("select");
      menu.id = "who-select";
      menu.setAttribute("aria-labelledby", "who-label");
      menu.append(new Option("Choisir", ""));
      for (const person of people) menu.append(new Option(person.name, person.id));
      menu.addEventListener("change", () => invoke("choose_who", { id: menu.value }).then(apply));
      whoBox.append(menu);
      whoBox.insertAdjacentHTML("beforeend", ICONS.chevrons);
    }
  }
  function focusWho() {
    const target = whoBox.querySelector("input:checked") || whoBox.querySelector("input, select");
    if (target) target.focus();
  }
  function fillProjects() {
    const open = state.open;
    const list = state.projects.slice();
    if (open && !list.some((project) => project.id === open.projectId)) {
      list.unshift({ id: open.projectId, name: open.projectName, url: open.projectUrl });
    }
    const signature = list.map((project) => `${project.id}\t${project.name}`).join("\n");
    if (signature !== shownProjects) {
      shownProjects = signature;
      select.replaceChildren(new Option(list.length ? "Choisir un projet" : "Aucun projet chargé", ""));
      for (const project of list) select.append(new Option(project.name, project.id));
    }
    const value = open ? open.projectId : (state.projectId || "");
    if (select.value !== value) select.value = value;
    select.disabled = !!open || !list.length;
  }
  function guidance() {
    if (!state.configured) return { text: "Renseignez le jeton et les deux bases dans Réglages.", alert: false };
    if (state.syncError && !state.queue.length) return { text: state.syncError, alert: true };
    if (!state.projects.length) return { text: "Chargez les projets.", alert: false };
    if (!state.who) return { text: "Choisissez qui vous êtes.", alert: false };
    if (!state.projectId) return { text: "Choisissez un projet.", alert: false };
    return null;
  }
  function syncLine() {
    const n = state.queue.length;
    if (state.syncBusy) return { text: "Envoi vers Notion…", alert: false };
    if (n) {
      if (state.offline) return { text: `Hors ligne, ${pendingText(n)}.`, alert: false };
      if (state.syncError) return { text: `${state.syncError} ${capital(pendingText(n))}.`, alert: true };
      return { text: `${capital(pendingText(n))}.`, alert: false };
    }
    return { text: state.last ? "Synchronisé" : "", alert: false };
  }
  function render() {
    if (!state) return;
    if (flashText && Date.now() > flashUntil) flashText = "";
    const open = state.open;
    app.dataset.phase = open ? "running" : "stopped";
    buildWho();
    const who = open ? open.who : state.who;
    for (const input of whoBox.querySelectorAll("input")) {
      input.checked = input.value === who;
      input.disabled = !!open;
    }
    const whoSelect = whoBox.querySelector("select");
    if (whoSelect) {
      whoSelect.value = who || "";
      whoSelect.disabled = !!open;
    }
    fillProjects();
    if (open) {
      primary.textContent = "Fin de tâche";
      primary.disabled = false;
    } else if (!state.configured) {
      primary.textContent = "Ouvrir les réglages";
      primary.disabled = false;
    } else if (!state.projects.length) {
      primary.textContent = loading ? "Connexion à Notion…" : "Charger les projets";
      primary.disabled = loading;
    } else {
      primary.textContent = "Début de tâche";
      primary.disabled = false;
    }
    let line = syncLine();
    const help = open ? null : guidance();
    if (flashText) line = { text: flashText, alert: false };
    else if (help && !state.syncBusy && !state.queue.length) line = help;
    statusEl.textContent = line.text;
    statusEl.classList.toggle("is-alert", line.alert);
    retry.hidden = !state.queue.length || state.syncBusy;
    retry.textContent = "Réessayer";
    const hasLink = !!(state.last && state.last.url) || !!(state.config && state.config.timeUrl);
    notionLink.disabled = !hasLink;
    notionLink.title = state.last && state.last.url
      ? "Ouvre la dernière entrée dans Notion"
      : "Ouvre la base Time Tracking dans Notion";
    const missingHotkey = state.configured && !state.hotkeyOn;
    notice.hidden = !missingHotkey;
    if (missingHotkey) {
      noticeText.textContent = "Le raccourci ⌥⇧M est déjà pris par une autre app.";
      noticeAction.hidden = true;
    }
    paintClock();
    if (screen === "settings") renderMac();
    fitPanel();
  }
  function renderMac() {
    const lines = [
      { ok: true, text: "Icône de la barre de menus affichée." },
      state.hotkeyOn
        ? { ok: true, text: "Raccourci ⌥⇧M actif." }
        : { ok: false, warn: true, text: "Raccourci ⌥⇧M : déjà pris par une autre app." },
      { ok: true, text: "Ouverture sous l'icône active." },
      state.notificationsOn
        ? { ok: true, text: `Alerte 3${NB}h active.` }
        : { ok: false, warn: true, text: `Alerte 3${NB}h : autorisation à donner.` },
    ];
    fillChecks($("mac-checks"), lines);
    $("notify-perm").hidden = !!state.notificationsOn;
    $("token-state").textContent = state.tokenConfigured
      ? "Un jeton est dans le Trousseau. Laissez le champ vide pour le conserver."
      : "Aucun jeton dans le Trousseau.";
    $("clear-token").disabled = !state.tokenConfigured;
  }

  function fieldInput(field) {
    const wrap = document.createElement("div");
    wrap.className = "field";
    const label = document.createElement("label");
    label.htmlFor = "cfg-" + field.key;
    label.textContent = field.label;
    const input = Object.assign(document.createElement("input"), {
      className: "input", type: "text", id: "cfg-" + field.key, autocomplete: "off", spellcheck: false,
    });
    wrap.append(label, input);
    return wrap;
  }
  for (const field of FIELDS) $(field.base === "time" ? "fields-time" : "fields-projects").append(fieldInput(field));

  function personRow(person) {
    const row = document.createElement("div");
    row.className = "person";
    const name = Object.assign(document.createElement("input"), {
      className: "input", type: "text", value: person.name, placeholder: "Nom", autocomplete: "off", spellcheck: false,
    });
    name.setAttribute("aria-label", "Nom");
    const id = Object.assign(document.createElement("input"), {
      className: "input", type: "text", value: person.id, placeholder: "Identifiant utilisateur", autocomplete: "off", spellcheck: false,
    });
    id.setAttribute("aria-label", "Identifiant Notion");
    const remove = Object.assign(document.createElement("button"), { className: "icon", type: "button", title: "Retirer" });
    remove.innerHTML = ICONS.remove;
    const label = () => remove.setAttribute("aria-label", `Retirer ${name.value.trim() || "cette personne"}`);
    label();
    name.addEventListener("input", label);
    remove.addEventListener("click", () => {
      if (peopleBox.children.length <= 1) return;
      const next = row.nextElementSibling || row.previousElementSibling;
      row.remove();
      markDirty();
      updateRemoveButtons();
      if (next) next.querySelector("input").focus();
    });
    row.append(name, id, remove);
    return row;
  }
  function updateRemoveButtons() {
    const only = peopleBox.children.length <= 1;
    for (const button of peopleBox.querySelectorAll("button")) button.disabled = only;
  }
  function fillSettings(conf) {
    $("cfg-time").value = conf.timeDs || "";
    $("cfg-projects").value = conf.projectsDs || "";
    $("cfg-token").value = "";
    const people = conf.people && conf.people.length ? conf.people : [{ name: "", id: "" }];
    peopleBox.replaceChildren(...people.map(personRow));
    updateRemoveButtons();
    for (const field of FIELDS) $("cfg-" + field.key).value = conf.fields[field.key] || "";
  }
  function readDraft() {
    const fields = {};
    for (const field of FIELDS) fields[field.key] = $("cfg-" + field.key).value.trim();
    const people = Array.from(peopleBox.children, (row) => {
      const [name, id] = row.querySelectorAll("input");
      return { name: name.value.trim(), id: id.value.trim() };
    });
    return {
      timeInput: $("cfg-time").value.trim(),
      projectsInput: $("cfg-projects").value.trim(),
      token: $("cfg-token").value,
      people,
      fields,
    };
  }
  function setError(inputId, text) {
    const input = $(inputId);
    const out = $(inputId + "-error");
    if (input) input.setAttribute("aria-invalid", text ? "true" : "false");
    if (out) {
      out.hidden = !text;
      out.textContent = text || "";
    }
  }
  function clearErrors() {
    setError("cfg-time", "");
    setError("cfg-projects", "");
    setError("cfg-token", "");
    $("people-error").hidden = true;
    for (const input of settingsView.querySelectorAll(".input")) input.setAttribute("aria-invalid", "false");
  }
  function fillChecks(list, lines) {
    list.replaceChildren(...lines.map((line) => {
      const item = document.createElement("li");
      item.className = line.wait ? "is-wait" : line.warn ? "is-warn" : (line.ok ? "is-ok" : "is-fail");
      item.innerHTML = line.wait ? ICONS.wait : (line.ok ? ICONS.ok : ICONS.fail);
      const text = document.createElement("span");
      text.textContent = line.text;
      item.append(text);
      return item;
    }));
  }
  function markDirty() {
    dirty = true;
    closeSettingsButton.textContent = "Annuler";
  }
  function setChecking(on) {
    checking = on;
    saveButton.disabled = on;
    testButton.disabled = on;
    saveButton.textContent = on ? "Vérification…" : "Enregistrer";
  }
  function markInvalid(ids) {
    for (const id of ids) {
      if (id === "people") {
        $("people-error").hidden = false;
        continue;
      }
      const input = $(id.startsWith("cfg-") ? id : "cfg-" + id);
      if (input) input.setAttribute("aria-invalid", "true");
      if (FIELDS.some((field) => field.key === id)) $("fields-group").open = true;
    }
  }
  async function runCheck(save) {
    if (checking) return;
    clearErrors();
    setChecking(true);
    fillChecks(checksEl, [{ wait: true, text: "Lecture des bases dans Notion…" }]);
    let result;
    try {
      result = await invoke(save ? "save_settings" : "check_settings", { draft: readDraft() });
    } catch (err) {
      setChecking(false);
      fillChecks(checksEl, [{ ok: false, text: String(err && err.message || err || "Échec de synchro. Réessayez.") }]);
      return;
    }
    setChecking(false);
    apply(result.view);
    if (result.timeError) setError("cfg-time", result.timeError);
    if (result.projectsError) setError("cfg-projects", result.projectsError);
    markInvalid(result.invalid || []);
    const peopleLine = (result.lines || []).find((line) => /personne|Identifiant/i.test(line.text));
    if (peopleLine && !peopleLine.ok) {
      $("people-error").hidden = false;
      $("people-error").textContent = peopleLine.text;
    }
    if (!result.ok && result.lines.some((line) => line.text.startsWith("Champ"))) $("fields-group").open = true;
    const lines = result.lines.slice();
    if (save && !result.ok) lines.push({ ok: false, text: "Réglages non enregistrés." });
    if (save && result.ok) {
      dirty = false;
      closeSettingsButton.textContent = "Fermer";
      $("cfg-token").value = "";
      fillSettings(result.view.config);
    }
    fillChecks(checksEl, lines);
    fitPanel();
  }

  function playViewEnter(view) {
    view.classList.remove("is-enter");
    // Force a reflow so the enter animation can restart on each screen change.
    void view.offsetWidth;
    view.classList.add("is-enter");
  }
  function revealPanel() {
    const root = document.documentElement;
    root.classList.remove("is-hiding");
    root.classList.remove("is-revealing");
    void root.offsetWidth;
    root.classList.add("is-revealing");
  }
  function openSettings() {
    if (screen === "settings" || !state) return;
    screen = "settings";
    fillSettings(state.config);
    clearErrors();
    checksEl.replaceChildren();
    dirty = false;
    closeSettingsButton.textContent = "Fermer";
    timerView.hidden = true;
    settingsView.hidden = false;
    playViewEnter(settingsView);
    renderMac();
    $("settings-title").focus();
    fitPanel();
  }
  function closeSettings() {
    if (screen === "timer") return;
    screen = "timer";
    settingsView.hidden = true;
    timerView.hidden = false;
    playViewEnter(timerView);
    render();
    $("open-settings").focus();
  }
  function fitPanel() {
    const active = screen === "settings" ? settingsView : timerView;
    const height = Math.ceil(active.scrollHeight + 8);
    invoke("fit_panel", { height }).catch(() => {});
  }

  primary.addEventListener("click", async () => {
    if (!state) return;
    if (!state.configured) {
      openSettings();
      return;
    }
    if (!state.open && !state.projects.length) {
      loading = true;
      render();
      try { apply(await invoke("refresh_projects")); }
      catch (err) { flashText = String(err); flashUntil = Date.now() + 6000; render(); }
      loading = false;
      render();
      return;
    }
    apply(await invoke("toggle_timer"));
  });
  select.addEventListener("change", () => invoke("choose_project", { id: select.value }).then(apply));
  retry.addEventListener("click", () => invoke("flush_queue").then(apply));
  $("open-settings").addEventListener("click", openSettings);
  closeSettingsButton.addEventListener("click", closeSettings);
  saveButton.addEventListener("click", () => runCheck(true));
  testButton.addEventListener("click", () => runCheck(false));
  $("clear-token").addEventListener("click", () => invoke("clear_token").then(apply));
  $("notify-perm").addEventListener("click", () => invoke("request_notifications").then(apply));
  $("reset").addEventListener("click", () => {
    fillSettings({ timeDs: "", projectsDs: "", people: [{ name: "", id: "" }], fields: DEFAULT_FIELDS });
    clearErrors();
    markDirty();
    fillChecks(checksEl, [{ ok: true, text: "Noms de champs d'origine. Les bases et les personnes ne sont pas remplies." }]);
  });
  $("add-person").addEventListener("click", () => {
    const row = personRow({ name: "", id: "" });
    peopleBox.append(row);
    updateRemoveButtons();
    markDirty();
    row.querySelector("input").focus();
    fitPanel();
  });
  settingsView.addEventListener("input", markDirty);
  $("fields-group").addEventListener("toggle", fitPanel);
  notionLink.addEventListener("click", () => invoke("open_notion").catch(() => {}));
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && screen === "settings") {
      event.preventDefault();
      closeSettings();
      return;
    }
    if (event.key === "Escape" && screen === "timer") {
      event.preventDefault();
      invoke("dismiss").catch(() => {});
      return;
    }
    if (event.repeat || event.altKey || !(event.metaKey || event.ctrlKey) || screen !== "timer") return;
    if (event.key === "Enter") {
      event.preventDefault();
      if (!primary.disabled) primary.click();
    } else if (/^[1-9]$/.test(event.key) && state && !state.open) {
      const project = state.projects[Number(event.key) - 1];
      if (project) {
        event.preventDefault();
        invoke("choose_project", { id: project.id }).then(apply);
      }
    }
  });
  window.addEventListener("resize", fitClock);
  window.addEventListener("online", () => invoke("flush_queue").then(apply).catch(() => {}));

  if (!tauri || !tauri.core) {
    statusEl.textContent = "Ouvrez Notion Time Tracker.";
  } else {
    tauri.event.listen("state-changed", (event) => apply(event.payload));
    tauri.event.listen("panel-shown", () => revealPanel());
    invoke("get_state").then((view) => {
      apply(view);
      revealPanel();
    });
    setInterval(() => {
      paintClock();      if (flashText && Date.now() > flashUntil) {
        flashText = "";
        render();
      }
    }, 250);
  }
})();
