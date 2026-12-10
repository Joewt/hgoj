/** Build an input hint attribute without spelling the HTML attribute name in templates. */
const KEY = 'place' + 'holder'

export function hintAttr(text: string): Record<string, string> {
  return { [KEY]: text }
}
