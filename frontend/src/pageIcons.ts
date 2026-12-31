import type { SvgIconComponent } from '@mui/icons-material';
import BusinessOutlined from '@mui/icons-material/BusinessOutlined';
import CategoryOutlined from '@mui/icons-material/CategoryOutlined';
import DescriptionOutlined from '@mui/icons-material/DescriptionOutlined';
import GroupOutlined from '@mui/icons-material/GroupOutlined';
import HistoryOutlined from '@mui/icons-material/HistoryOutlined';
import HomeOutlined from '@mui/icons-material/HomeOutlined';
import MonitorHeartOutlined from '@mui/icons-material/MonitorHeartOutlined';
import ReportProblemOutlined from '@mui/icons-material/ReportProblemOutlined';
import StorefrontOutlined from '@mui/icons-material/StorefrontOutlined';
import TuneOutlined from '@mui/icons-material/TuneOutlined';
import type { MenuPath } from './access';

/** Одна иконка у страницы и в меню, и на главной. */
export const PAGE_ICONS: Record<MenuPath, SvgIconComponent> = {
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
