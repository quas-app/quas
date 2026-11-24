export type FuzzyMatch = {
  score: number;
  /** Indexes of the matched characters in the text, for highlighting. */
  positions: number[];
};

const WORD_START = /[-_./ ]/;

/**
 * Matches `query` against `text` as a subsequence, ignoring case. Higher
 * scores mean better matches: consecutive characters and characters at the
 * start of a word count more, and shorter texts win ties. Returns null when
 * the text does not contain the query's characters in order.
 */
export function fuzzyMatch(query: string, text: string): FuzzyMatch | null {
  const needle = query.toLowerCase();
  const haystack = text.toLowerCase();
  const positions: number[] = [];
  let score = 0;
  let from = 0;
  for (const char of needle) {
    const found = haystack.indexOf(char, from);
    if (found < 0) return null;
    score += 1;
    if (positions.length > 0 && found === positions[positions.length - 1] + 1) score += 2;
    if (found === 0 || WORD_START.test(haystack[found - 1])) score += 3;
    positions.push(found);
    from = found + 1;
  }
  return { score: score - haystack.length / 100, positions };
}
