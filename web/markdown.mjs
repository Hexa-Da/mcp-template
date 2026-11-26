import MarkdownIt from './vendor/markdown-it.esm.min.mjs';

export const markdown = MarkdownIt({ html: false, breaks: true, linkify: true });

// Une image proposée par le modèle ne doit pas déclencher de requête depuis la session.
markdown.renderer.rules.image = (tokens, i, options, env, renderer) =>
  markdown.utils.escapeHtml(renderer.renderInlineAsText(tokens[i].children, options, env));

// Un lien s'ouvre dans un nouvel onglet, sans donner à la destination accès à cette page.
markdown.renderer.rules.link_open = (tokens, i, options, env, renderer) => {
  tokens[i].attrSet('target', '_blank');
  tokens[i].attrSet('rel', 'noopener noreferrer');
  return renderer.renderToken(tokens, i, options);
};

// markdown-it aligne les cellules avec un style inline, bloqué par la CSP du chat.
markdown.renderer.rules.th_open = markdown.renderer.rules.td_open = (tokens, i, options, env, renderer) => {
  const cell = tokens[i];
  const style = cell.attrGet('style');
  if (style) cell.attrs = [['class', style.replace('text-align:', 'align-')]];
  return renderer.renderToken(tokens, i, options);
};
