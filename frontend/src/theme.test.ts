import { getContrastRatio } from '@mui/material/styles';
import { expect, it } from 'vitest';
import { TONES, theme } from './theme';

const { palette } = theme;
const READABLE = 4.5;

it('текст статусов читается на своём фоне', () => {
  for (const [name, { background, text }] of Object.entries(TONES)) {
    expect(getContrastRatio(text, background), name).toBeGreaterThanOrEqual(READABLE);
  }
});

it('кнопки читаются и с заливкой, и без неё', () => {
  for (const name of ['primary', 'info', 'success', 'warning', 'error'] as const) {
    const { main, contrastText } = palette[name];
    expect(getContrastRatio(contrastText, main), `${name}, заливка`).toBeGreaterThanOrEqual(READABLE);
    expect(getContrastRatio(main, palette.background.paper), `${name}, на карточке`).toBeGreaterThanOrEqual(READABLE);
    expect(getContrastRatio(main, palette.background.default), `${name}, на фоне`).toBeGreaterThanOrEqual(READABLE);
  }
});

it('обычный и приглушённый текст читается на карточке и на фоне', () => {
  for (const text of [palette.text.primary, palette.text.secondary]) {
    for (const back of [palette.background.paper, palette.background.default]) {
      expect(getContrastRatio(text, back), `${text} на ${back}`).toBeGreaterThanOrEqual(READABLE);
    }
  }
});
