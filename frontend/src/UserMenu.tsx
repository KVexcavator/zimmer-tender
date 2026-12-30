import { useState } from 'react';
import { Button, Menu, MenuItem, Typography } from '@mui/material';
import { Link } from 'react-router-dom';
import { ROLE_LABELS } from './access';
import type { Me } from './api';

type Props = { me: Me; busy: boolean; onLogout: () => void };

export function UserMenu({ me, busy, onLogout }: Props) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const close = () => setAnchor(null);
  return (
    <>
      <Button
        color="inherit"
        disabled={busy}
        aria-haspopup="menu"
        aria-expanded={anchor !== null}
        onClick={(e) => setAnchor(e.currentTarget)}
        sx={{ display: 'block', textAlign: 'right', textTransform: 'none', lineHeight: 1.3 }}
      >
        {me.full_name} ▾
        <Typography variant="caption" component="div">{ROLE_LABELS[me.role]}</Typography>
      </Button>
      <Menu anchorEl={anchor} open={anchor !== null} onClose={close}>
        {!me.must_change_password && <MenuItem component={Link} to="/password" onClick={close}>Сменить пароль</MenuItem>}
        <MenuItem onClick={() => { close(); onLogout(); }}>Выйти</MenuItem>
      </Menu>
    </>
  );
}
