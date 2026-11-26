import { markdown } from './markdown.mjs';

// Contrat avec le serveur : POST ./api/chat {"message"} répond {"message"} ou, en erreur, {"error"}.
const CHAT_URL = './api/chat';
const TEXT = {
  you: 'Vous',
  assistant: 'Assistant',
  working: 'Traitement de votre demande…',
  done: 'Réponse reçue.',
  empty: 'Saisissez un message.',
  unreachable: 'Impossible de joindre le serveur.',
  unreadable: 'La réponse du serveur est illisible.',
  failed: (status) => `La demande a échoué (HTTP ${status}).`,
};

const byId = (id) => document.getElementById(id);
const log = byId('messages');
const message = byId('message');
const form = byId('chat-form');
const composer = byId('composer');
let busy = false;

function status(text, error = false) {
  byId('status').textContent = error ? `Erreur : ${text}` : text;
  byId('status').dataset.error = String(error);
}

function appendMessage(author, text) {
  const assistant = author === TEXT.assistant;
  const turn = document.createElement('div');
  turn.className = assistant ? 'turn' : 'turn user';
  const name = document.createElement('strong');
  name.textContent = author;
  const content = document.createElement('div');
  if (assistant) {
    content.className = 'markdown';
    content.innerHTML = markdown.render(text);
  } else content.textContent = text;
  turn.append(name, content);
  log.append(turn);
  log.tabIndex = 0;
  log.scrollTop = log.scrollHeight;
}

async function ask(text) {
  let response;
  try {
    response = await fetch(CHAT_URL, {
      method: 'POST', mode: 'same-origin', credentials: 'same-origin', cache: 'no-store', redirect: 'error',
      headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
      body: JSON.stringify({ message: text }),
    });
  } catch {
    throw new Error(TEXT.unreachable);
  }
  const data = await response.json().catch(() => null);
  if (!response.ok) {
    throw new Error(typeof data?.error === 'string' && data.error.trim() ? data.error : TEXT.failed(response.status));
  }
  if (typeof data?.message !== 'string') throw new Error(TEXT.unreadable);
  return data.message;
}

async function send() {
  const text = message.value.trim();
  if (busy) return;
  if (!text) { status(TEXT.empty, true); message.focus(); return; }
  busy = true;
  composer.disabled = true;
  status(TEXT.working);
  message.value = '';
  appendMessage(TEXT.you, text);
  try {
    appendMessage(TEXT.assistant, await ask(text));
    status(TEXT.done);
  } catch (error) {
    status(error.message, true);
  } finally {
    busy = false;
    composer.disabled = false;
    message.focus();
  }
}

form.addEventListener('submit', (event) => { event.preventDefault(); send(); });
message.addEventListener('keydown', (event) => {
  if (event.defaultPrevented || event.key !== 'Enter' || event.shiftKey || event.ctrlKey || event.altKey || event.metaKey || event.isComposing || event.keyCode === 229) return;
  event.preventDefault();
  if (!event.repeat) form.requestSubmit();
});
// Quitter la page efface le fil de conversation : pas de restauration depuis le cache de navigation.
window.addEventListener('pageshow', (event) => { if (event.persisted) window.location.reload(); });
message.focus();
