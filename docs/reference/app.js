const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
const labels = { inbox: 'Inbox', do: 'Do', next: 'Next', waiting: 'Waiting', later: 'Later', done: 'Done', dropped: 'Dropped' };
const icons = { created: '+', status: '↗', updated: '✎' };
let tasks = [];
let activity = [];
let stats = {};
let currentView = 'overview';
let focusStatus = 'do';
let toastTimer;
let lastAutoBackupAt = 0;

const escapeHtml = (value = '') => String(value).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const dateText = value => value ? new Date(`${value}T12:00:00`).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) : '';
const timeText = value => {
  const date = new Date(value);
  const delta = Date.now() - date.getTime();
  if (delta < 60_000) return 'just now';
  if (delta < 3_600_000) return `${Math.floor(delta / 60_000)}m ago`;
  if (delta < 86_400_000) return `${Math.floor(delta / 3_600_000)}h ago`;
  if (delta < 604_800_000) return `${Math.floor(delta / 86_400_000)}d ago`;
  return date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
};
const isOverdue = task => task.due_date && task.due_date < new Date().toISOString().slice(0, 10) && !['done', 'dropped'].includes(task.status);
const dateClass = task => isOverdue(task) ? 'overdue' : task.due_date ? 'soon' : '';

async function api(url, options = {}) {
  const response = await fetch(url, { ...options, headers: { ...(options.body ? { 'Content-Type': 'application/json' } : {}), ...(options.headers || {}) } });
  const data = response.headers.get('content-type')?.includes('application/json') ? await response.json() : null;
  if (!response.ok) throw new Error(data?.error || `Request failed (${response.status})`);
  return data;
}
async function refresh() {
  try {
    const query = $('#search').value.trim();
    const [taskData, activityData, statData] = await Promise.all([
      api(`/api/tasks${query ? `?q=${encodeURIComponent(query)}` : ''}`), api('/api/activity'), api('/api/stats')
    ]);
    tasks = taskData; activity = activityData; stats = statData;
    render();
  } catch (error) { toast(`Couldn't load your tasks: ${error.message}`); }
}
function render() {
  $('#today-label').textContent = new Date().toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric' }).toUpperCase();
  $('#stat-open').textContent = stats.open ?? 0;
  $('#stat-due').textContent = stats.due_soon ?? 0;
  $('#stat-overdue').textContent = stats.overdue ?? 0;
  $('#stat-done').textContent = stats.done_month ?? 0;
  $('#nav-open').textContent = stats.open ?? 0;
  $('#do-count').textContent = tasks.filter(t => t.status === 'do').length;
  $('#inbox-count').textContent = tasks.filter(t => t.status === 'inbox').length;
  $('#next-count').textContent = tasks.filter(t => t.status === 'next').length;
  renderFocus(); renderActivityPreview(); renderParked(); renderBoard(); renderHistory();
}
function taskMeta(task) {
  const bits = [`<span class="priority-pill priority-${task.priority}">${task.priority === 'H' ? 'HIGH' : task.priority === 'M' ? 'MED' : 'LOW'}</span>`];
  if (task.project) bits.push(`<span>${escapeHtml(task.project)}</span>`);
  if (task.due_date) bits.push(`<span class="task-date ${dateClass(task)}">${isOverdue(task) ? 'Overdue · ' : 'Due · '}${dateText(task.due_date)}</span>`);
  return bits.join('');
}
function taskRow(task, compact = false) {
  const complete = task.status === 'done';
  return `<article class="task-row ${complete ? 'completed' : ''}" data-task="${task.id}">
    <button class="task-check" data-complete="${task.id}" aria-label="${complete ? 'Reopen' : 'Mark done'}: ${escapeHtml(task.title)}">${complete ? '✓' : ''}</button>
    <div class="task-main" data-edit="${task.id}"><div class="task-title">${escapeHtml(task.title)}</div><div class="task-meta">${taskMeta(task)}</div>${!compact && task.details ? `<div class="task-details-preview">${escapeHtml(task.details)}</div>` : ''}</div>
    <button class="task-edit" data-edit="${task.id}" aria-label="Edit task">···</button>
  </article>`;
}
function renderFocus() {
  const visible = tasks.filter(t => t.status === focusStatus).slice(0, 7);
  const list = $('#focus-list');
  list.innerHTML = visible.length ? visible.map(task => taskRow(task)).join('') : `<div class="empty-state"><b>${focusStatus === 'do' ? 'Nothing on your plate here.' : focusStatus === 'inbox' ? 'Inbox is clear.' : 'No tasks queued up.'}</b>${focusStatus === 'do' ? 'Pick one small thing, or let this space stay quiet.' : 'You can add something whenever it comes up.'}</div>`;
  bindTaskActions(list);
}
function activityMarkup(event) {
  const kind = event.kind || 'updated';
  return `<div class="activity-item"><span class="activity-symbol ${kind}">${icons[kind] || '·'}</span><div class="activity-copy"><b>${escapeHtml(event.task_title)}</b><br>${escapeHtml(event.summary)}<time>${timeText(event.occurred_at)}</time></div></div>`;
}
function renderActivityPreview() {
  const list = $('#activity-preview');
  const recent = activity.slice(0, 5);
  list.innerHTML = recent.length ? recent.map(activityMarkup).join('') : '<div class="empty-state">Your task history will show up here as things move.</div>';
}
function renderParked() {
  const parked = tasks.filter(t => t.status === 'later').slice(0, 8);
  const list = $('#later-preview');
  list.innerHTML = parked.length ? parked.map(t => `<button class="parked-chip" data-edit="${t.id}"><b>${escapeHtml(t.title)}</b><span>${t.priority === 'L' ? 'LOW STAKES' : `${escapeHtml(t.project || 'PARKED')} · ${t.priority === 'H' ? 'HIGH' : 'MEDIUM'}`}</span></button>`).join('') : '<div class="empty-state">Nothing parked yet. Put a maybe-task here and get it out of the way.</div>';
  $$('[data-edit]', list).forEach(button => button.addEventListener('click', () => openTask(button.dataset.edit)));
}
const boardColumns = [
  { id: 'inbox', name: 'Inbox', css: 'inbox' }, { id: 'do', name: 'Do now', css: 'do' },
  { id: 'next', name: 'Next', css: 'next' }, { id: 'waiting', name: 'Waiting', css: 'waiting' }, { id: 'later', name: 'Later', css: 'later' },
  { id: 'done', name: 'Done', css: 'done' }, { id: 'dropped', name: 'Dropped', css: 'dropped' }
];
function renderBoard() {
  const filter = $('#board-filter').value;
  let columns = boardColumns;
  if (filter === 'active') columns = boardColumns.filter(c => !['done', 'dropped'].includes(c.id));
  if (filter === 'done') columns = boardColumns.filter(c => c.id === 'done');
  if (filter === 'dropped') columns = boardColumns.filter(c => c.id === 'dropped');
  $('#board').innerHTML = columns.map(col => {
    const items = tasks.filter(t => t.status === col.id);
    const cards = items.length ? items.map(t => `<article class="board-card">
      <div class="board-card-title" data-edit="${t.id}">${escapeHtml(t.title)}</div>
      <div class="task-meta">${taskMeta(t)}</div>
      <div class="card-bottom"><select class="card-status" data-move="${t.id}" aria-label="Move ${escapeHtml(t.title)}">${boardColumns.map(c => `<option value="${c.id}" ${t.status === c.id ? 'selected' : ''}>${c.name}</option>`).join('')}</select>${t.status !== 'done' && t.status !== 'dropped' ? `<button class="card-done" data-complete="${t.id}">✓ Done</button>` : ''}</div>
    </article>`).join('') : '<div class="empty-column">Nothing here right now</div>';
    return `<section class="board-column column-${col.css}"><div class="column-heading"><span class="column-dot"></span>${col.name}<span class="column-count">${items.length}</span></div>${['done','dropped'].includes(col.id) ? '' : `<button class="column-add" data-add-status="${col.id}">+ Add to ${col.name.toLowerCase()}</button>`}${cards}</section>`;
  }).join('');
  bindTaskActions($('#board'));
  $$('[data-move]', $('#board')).forEach(select => select.addEventListener('change', async () => {
    try { await updateTask(select.dataset.move, { status: select.value }); toast(`Moved to ${labels[select.value]}.`); }
    catch (error) { toast(error.message); }
  }));
  $$('[data-add-status]', $('#board')).forEach(button => button.addEventListener('click', () => openTask(null, button.dataset.addStatus)));
}
function renderHistory() {
  const filter = $('#history-filter').value;
  const items = filter === 'all' ? activity : activity.filter(event => event.kind === filter);
  $('#history-count').textContent = `${items.length} ${items.length === 1 ? 'event' : 'events'} · kept in your local database`;
  $('#history-list').innerHTML = items.length ? items.map(event => `<article class="history-event"><time class="history-date">${dateText(event.occurred_at.slice(0,10))}</time><span class="history-dot ${event.kind}">${icons[event.kind] || '·'}</span><div class="history-description"><b>${escapeHtml(event.task_title)}</b><br>${escapeHtml(event.summary)}</div><time class="history-time">${new Date(event.occurred_at).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })}</time></article>`).join('') : '<div class="empty-state">No activity matches this view yet.</div>';
}
function bindTaskActions(root) {
  $$('[data-complete]', root).forEach(button => button.addEventListener('click', async event => {
    event.stopPropagation(); const task = tasks.find(t => t.id === button.dataset.complete); if (!task) return;
    const status = task.status === 'done' ? 'do' : 'done';
    try { await updateTask(task.id, { status }); toast(status === 'done' ? 'Nice. Marked done.' : 'Task reopened.'); }
    catch (error) { toast(error.message); }
  }));
  $$('[data-edit]', root).forEach(button => button.addEventListener('click', event => { event.stopPropagation(); openTask(button.dataset.edit); }));
}
function showView(view) {
  currentView = view;
  $$('.view-panel').forEach(panel => panel.classList.add('hidden'));
  $(`#${view}-view`).classList.remove('hidden');
  $$('.nav-item').forEach(button => button.classList.toggle('active', button.dataset.view === view));
  $('#view-crumb').textContent = view === 'overview' ? 'Overview' : view === 'board' ? 'Board' : 'History';
  window.scrollTo({ top: 0, behavior: 'smooth' });
}
function openTask(id = null, defaultStatus = 'inbox') {
  const task = id ? tasks.find(item => item.id === id) : null;
  $('#task-form').reset(); $('#form-error').textContent = '';
  $('#task-id').value = task?.id || '';
  $('#task-title').value = task?.title || '';
  $('#task-priority').value = task?.priority || 'M';
  $('#task-status').value = task?.status || defaultStatus;
  $('#task-due').value = task?.due_date || '';
  $('#task-project').value = task?.project || '';
  $('#task-details').value = task?.details || '';
  $('#dialog-eyebrow').textContent = task ? 'EDIT TASK' : 'NEW TASK';
  $('#dialog-title').textContent = task ? 'Make a change.' : 'Get it out of your head.';
  $('.save-label').textContent = task ? 'Save changes' : 'Save task';
  $('#task-dialog').showModal();
  setTimeout(() => $('#task-title').focus(), 20);
}
async function updateTask(id, patch) {
  await api(`/api/tasks/${id}`, { method: 'POST', body: JSON.stringify(patch) });
  await refresh();
}

function downloadBackup(reason) {
  const link = document.createElement('a');
  link.href = `/api/backup?trigger=${encodeURIComponent(reason)}&t=${Date.now()}`;
  link.style.display = 'none';
  document.body.append(link);
  link.click();
  setTimeout(() => link.remove(), 1500);
}
function automaticBackup(reason) {
  const now = Date.now();
  if (now - lastAutoBackupAt < 2500) return;
  lastAutoBackupAt = now;
  downloadBackup(reason);
  if (reason === 'focus-change') toast('A database backup download has started.');
}
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'hidden') automaticBackup('leave-dashboard');
});
window.addEventListener('pagehide', () => automaticBackup('leave-dashboard'));

function toast(message) {
  const node = $('#toast'); node.textContent = message; node.classList.add('show');
  clearTimeout(toastTimer); toastTimer = setTimeout(() => node.classList.remove('show'), 2300);
}

$$('.nav-item').forEach(button => button.addEventListener('click', () => showView(button.dataset.view)));
$$('[data-open-board]').forEach(button => button.addEventListener('click', () => showView('board')));
$$('[data-open-history]').forEach(button => button.addEventListener('click', () => showView('history')));
$$('.focus-tab').forEach(button => button.addEventListener('click', () => {
  const changed = focusStatus !== button.dataset.focus;
  focusStatus = button.dataset.focus;
  $$('.focus-tab').forEach(tab => tab.classList.toggle('active', tab === button));
  renderFocus();
  if (changed) automaticBackup('focus-change');
}));
$('#new-task-side').addEventListener('click', () => openTask());
$('#new-task-top').addEventListener('click', () => openTask());
$('#add-inline').addEventListener('click', () => openTask(null, focusStatus));
$('.close-dialog').addEventListener('click', () => $('#task-dialog').close());
$('.cancel-dialog').addEventListener('click', () => $('#task-dialog').close());
$('#task-form').addEventListener('submit', async event => {
  event.preventDefault();
  const id = $('#task-id').value;
  const payload = {
    title: $('#task-title').value.trim(), priority: $('#task-priority').value,
    status: $('#task-status').value, due_date: $('#task-due').value || null,
    project: $('#task-project').value.trim(), details: $('#task-details').value.trim()
  };
  try {
    if (id) await api(`/api/tasks/${id}`, { method: 'POST', body: JSON.stringify(payload) });
    else await api('/api/tasks', { method: 'POST', body: JSON.stringify(payload) });
    $('#task-dialog').close(); await refresh(); toast(id ? 'Saved your changes.' : 'Task added.');
  } catch (error) { $('#form-error').textContent = error.message; }
});
$('#board-filter').addEventListener('change', renderBoard);
$('#history-filter').addEventListener('change', renderHistory);
let searchTimer;
$('#search').addEventListener('input', () => { clearTimeout(searchTimer); searchTimer = setTimeout(refresh, 180); });
$('#backup-button').addEventListener('click', () => { downloadBackup('manual'); toast('Preparing your local backup…'); });
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && $('#task-dialog').open) $('#task-dialog').close();
  if (event.target.matches('input,textarea,select,[contenteditable=true]') || $('#task-dialog').open || event.metaKey || event.ctrlKey || event.altKey) return;
  if (event.key.toLowerCase() === 'n') { event.preventDefault(); openTask(); }
  if (event.key === '/') { event.preventDefault(); $('#search').focus(); }
});
refresh();
