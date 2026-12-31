import { useState } from 'react';
import { Box, Button, Menu, MenuItem } from '@mui/material';
import { Link, NavLink, matchPath, useLocation } from 'react-router-dom';
import { menuFor } from './access';
import type { MenuEntry } from './access';
import type { Me } from './api';

const BUTTON = { px: 0.75, minWidth: 0 };

export function MainMenu({ me }: { me: Me | null }) {
  return (
    <Box component="nav" sx={{ display: 'flex', flexWrap: 'wrap', flexGrow: 1 }}>
      {menuFor(me).map((entry) => (entry.pages
        ? <Group key={entry.title} title={entry.title} pages={entry.pages} />
        : (
          <Button key={entry.path} component={NavLink} to={entry.path} end color="inherit" sx={{ ...BUTTON, '&.active': { textDecoration: 'underline' } }}>
            {entry.title}
          </Button>
        )
      ))}
    </Box>
  );
}

function Group({ title, pages }: Extract<MenuEntry, { pages: unknown }>) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const { pathname } = useLocation();
  const close = () => setAnchor(null);
  /** Вложенные страницы тоже считаются: `/tender-types/7` относится к «Типам тендеров». */
  const isOpen = (path: string) => matchPath({ path, end: false }, pathname) !== null;
  return (
    <>
      <Button
        color="inherit"
        aria-haspopup="menu"
        aria-expanded={anchor !== null}
        onClick={(e) => setAnchor(e.currentTarget)}
        sx={{ ...BUTTON, textDecoration: pages.some((page) => isOpen(page.path)) ? 'underline' : 'none' }}
      >
        {title} ▾
      </Button>
      <Menu anchorEl={anchor} open={anchor !== null} onClose={close}>
        {pages.map((page) => (
          <MenuItem key={page.path} component={Link} to={page.path} selected={isOpen(page.path)} onClick={close}>{page.title}</MenuItem>
        ))}
      </Menu>
    </>
  );
}
