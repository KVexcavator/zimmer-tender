import { useState } from 'react';
import type { ChangeEventHandler } from 'react';
import Visibility from '@mui/icons-material/Visibility';
import VisibilityOff from '@mui/icons-material/VisibilityOff';
import { IconButton, InputAdornment, TextField } from '@mui/material';

type Props = {
  label: string;
  value: string;
  onChange: ChangeEventHandler<HTMLInputElement>;
  error?: boolean;
  helperText?: string;
  autoComplete: 'current-password' | 'new-password';
  minLength?: number;
};

/** Поле пароля с глазком. Сначала пароль всегда скрыт. */
export function PasswordField({ autoComplete, minLength, ...field }: Props) {
  const [shown, setShown] = useState(false);
  const action = shown ? 'Скрыть пароль' : 'Показать пароль';
  return (
    <TextField
      {...field}
      required
      type={shown ? 'text' : 'password'}
      // Edge рисует в таком поле свой глазок, второй не нужен.
      sx={{ '& input::-ms-reveal': { display: 'none' } }}
      slotProps={{
        htmlInput: { autoComplete, minLength },
        input: {
          endAdornment: (
            <InputAdornment position="end">
              {/* preventDefault оставляет курсор в поле. */}
              <IconButton edge="end" aria-label={action} title={action} onMouseDown={(e) => e.preventDefault()} onClick={() => setShown(!shown)}>
                {shown ? <VisibilityOff /> : <Visibility />}
              </IconButton>
            </InputAdornment>
          ),
        },
      }}
    />
  );
}
