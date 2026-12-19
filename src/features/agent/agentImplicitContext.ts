/**
 * Detect when a user message likely refers to the open Writing/Knowledge
 * document without an explicit attach chip — so we inject that document only
 * then, not on every Agent submit.
 */

const IMPLICIT_CONTEXT_PATTERN =
  /这(?:篇|章|段|个|条|份)?|该(?:篇|章|段|条)?|当前|本文|此文|上面|下面|这段|这篇|这章|这条|这份|续写|扩写|缩写|润色|改写|修改(?:一下|下)?|帮我改|继续写|根据这|看看这|补充一下|完善一下|整理一下|这段话|这篇设定|这个设定|这个条目|这条设定|这个角色|这篇文|\bthis\s+(?:chapter|entry|article|passage|text|doc(?:ument)?|section|one)\b|\bthe\s+(?:above|current)\b|\bcurrent\s+(?:chapter|entry|article|document)\b|\brewrite\s+this\b|\bedit\s+this\b|\bpolish\s+this\b|\bfix\s+this\b|\bcontinue\s+(?:writing|from)\b|\bbased\s+on\s+this\b|\bexpand\s+this\b|\bshorten\s+this\b/i;

/**
 * True when the prompt looks like it needs the currently open document
 * (deixis / edit-the-open-thing) rather than a fresh unrelated request.
 */
export function messageImpliesOpenDocumentContext(message: string): boolean {
  const text = message.trim();
  if (text.length < 2) {
    return false;
  }
  return IMPLICIT_CONTEXT_PATTERN.test(text);
}
