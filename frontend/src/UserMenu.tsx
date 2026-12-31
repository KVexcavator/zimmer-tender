import { useState } from 'react';
import ExpandMore from '@mui/icons-material/ExpandMore';
import { Box, Button, Menu, MenuItem, Typography } from '@mui/material';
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
        endIcon={<ExpandMore />}
        sx={{ textAlign: 'right', lineHeight: 1.3 }}
      >
        <Box>
          {me.full_name}
          <Typography variant="caption" component="div" color="textSecondary">{ROLE_LABELS[me.role]}</Typography>
        </Box>
      </Button>
      <Menu anchorEl={anchor} open={anchor !== null} onClose={close}>
        {!me.must_change_password && <MenuItem component={Link} to="/password" onClick={close}>Сменить пароль</MenuItem>}
        <MenuItem onClick={() => { close(); onLogout(); }}>Выйти</MenuItem>
      </Menu>
    </>
  );
}
