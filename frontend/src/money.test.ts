import { describe, expect, it } from 'vitest';
import { formatTiyn, parseTenge } from './money';

describe('tiyn formatting', () => {
  it('formats zero and one tiyn', () => {
    expect(formatTiyn(0)).toBe('0,00 ₸');
    expect(formatTiyn(1)).toBe('0,01 ₸');
  });

  it('formats millions', () => {
    expect(formatTiyn(125000050)).toBe('1 250 000,50 ₸');
  });

  it('parses spaces and comma', () => {
    expect(parseTenge('1 250 000,50')).toBe(125000050);
  });
});
