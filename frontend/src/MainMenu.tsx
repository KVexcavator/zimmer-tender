import type { SvgIconComponent } from '@mui/icons-material';
import BusinessOutlined from '@mui/icons-material/BusinessOutlined';
import CategoryOutlined from '@mui/icons-material/CategoryOutlined';
import Close from '@mui/icons-material/Close';
import DescriptionOutlined from '@mui/icons-material/DescriptionOutlined';
import GroupOutlined from '@mui/icons-material/GroupOutlined';
import HistoryOutlined from '@mui/icons-material/HistoryOutlined';
import HomeOutlined from '@mui/icons-material/HomeOutlined';
import MonitorHeartOutlined from '@mui/icons-material/MonitorHeartOutlined';
import ReportProblemOutlined from '@mui/icons-material/ReportProblemOutlined';
import StorefrontOutlined from '@mui/icons-material/StorefrontOutlined';
import TuneOutlined from '@mui/icons-material/TuneOutlined';
import { Box, Drawer, IconButton, List, ListItem, ListItemButton, ListItemIcon, ListItemText, ListSubheader, Stack } from '@mui/material';
import { Link, matchPath, useLocation } from 'react-router-dom';
import { Brand } from './Brand';
import type { MenuEntry, MenuItem, MenuPath } from './access';

const WIDTH = 264;

const ICONS: Record<MenuPath, SvgIconComponent> = {
  '/': HomeOutlined,
  '/profile': BusinessOutlined,
  '/suppliers': StorefrontOutlined,
  '/users': GroupOutlined,
  '/tender-types': DescriptionOutlined,
  '/categories': CategoryOutlined,
  '/settings': TuneOutlined,
  '/audit': HistoryOutlined,
  '/errors': ReportProblemOutlined,
  '/status': MonitorHeartOutlined,
};

type Props = { entries: MenuEntry[]; open: boolean; onClose: () => void };

/** На широком экране меню всегда слева, на узком выезжает по кнопке в шапке. */
export function MainMenu({ entries, open, onClose }: Props) {
  const paper = { paper: { sx: { width: WIDTH, borderRight: 1, borderColor: 'divider', scrollbarWidth: 'thin' } } };
  return (
    <>
      <Drawer variant="permanent" sx={{ display: { xs: 'none', md: 'block' }, width: WIDTH, flexShrink: 0 }} slotProps={paper}><Content entries={entries} /></Drawer>
      <Drawer open={open} onClose={onClose} sx={{ display: { md: 'none' } }} slotProps={paper}><Content entries={entries} onClose={onClose} /></Drawer>
    </>
  );
}

/** `onClose` есть только у выезжающего меню: там нужен крестик, а переход закрывает меню сам. */
function Content({ entries, onClose }: { entries: MenuEntry[]; onClose?: () => void }) {
  const single = entries.flatMap((entry) => (entry.pages ? [] : [entry]));
  const groups = entries.flatMap((entry) => (entry.pages ? [entry] : []));
  return (
    <Box component="nav" aria-label="Основное меню" sx={{ px: 1.5, pb: 2 }}>
      <Stack direction="row" sx={{ px: 1.5, height: 64, whiteSpace: 'nowrap', alignItems: 'center', justifyContent: 'space-between' }}>
        <Brand />
        {onClose && <IconButton edge="end" aria-label="Закрыть меню" title="Закрыть меню" onClick={onClose}><Close /></IconButton>}
      </Stack>
      <Items pages={single} onSelect={onClose} />
      {groups.map(({ title, pages }) => <Items key={title} title={title} pages={pages} onSelect={onClose} />)}
    </Box>
  );
}

function Items({ title, pages, onSelect }: { title?: string; pages: MenuItem[]; onSelect?: () => void }) {
  const { pathname } = useLocation();
  return (
    <List
      aria-label={title}
      subheader={title && <ListSubheader component="div" disableSticky sx={{ px: 1.5, lineHeight: '32px', bgcolor: 'transparent' }}>{title}</ListSubheader>}
    >
      {pages.map(({ path, title: page }) => {
        // Вложенная страница тоже считается: `/tender-types/7` относится к «Типам тендеров».
        const current = matchPath({ path, end: path === '/' }, pathname) !== null;
        const Icon = ICONS[path];
        return (
          <ListItem key={path} disablePadding>
            <ListItemButton component={Link} to={path} selected={current} aria-current={current ? 'page' : undefined} onClick={onSelect}>
              <ListItemIcon><Icon /></ListItemIcon>
              <ListItemText primary={page} />
            </ListItemButton>
          </ListItem>
        );
      })}
    </List>
  );
}
