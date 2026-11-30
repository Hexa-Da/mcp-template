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
  failed: (status) => `La demande a échoué (HTTP ${status}).`,
};

const byId = (id) => document.getElementById(id);
const conversation = byId('conversation');
const status = byId('status');
const form = byId('form');
const composer = byId('composer');
const message = byId('message');
let busy = false;

function setStatus(text, error = false) {
  status.textContent = error ? `Erreur : ${text}` : text;
  status.dataset.error = String(error);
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
  conversation.append(turn);
  conversation.scrollTop = conversation.scrollHeight;
}

async function ask(text) {
  let response;
  try {
    response = await fetch(CHAT_URL, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ message: text }),
    });
  } catch {
    throw new Error(TEXT.unreachable);
  }
  const data = await response.json();
  if (response.ok) return data.message;
  throw new Error(data.error || TEXT.failed(response.status));
}

async function send() {
  const text = message.value.trim();
  if (busy) return;
  if (!text) {
    message.value = '';
    setStatus(TEXT.empty, true);
    message.focus();
    return;
  }
  busy = true;
  composer.disabled = true;
  setStatus(TEXT.working);
  message.value = '';
  appendMessage(TEXT.you, text);
  try {
    appendMessage(TEXT.assistant, await ask(text));
    setStatus(TEXT.done);
  } catch (error) {
    setStatus(error.message, true);
  } finally {
    busy = false;
    composer.disabled = false;
    message.focus();
  }
}

form.addEventListener('submit', (event) => { event.preventDefault(); send(); });
message.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter' || event.shiftKey) return;
  event.preventDefault();
  if (!event.repeat) form.requestSubmit();
});
message.focus();
