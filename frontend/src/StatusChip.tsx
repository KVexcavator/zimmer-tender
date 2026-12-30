import { Chip } from '@mui/material';
import { STATUSES } from './supplier';
import type { SupplierStatus } from './supplier';

export function StatusChip({ status }: { status: SupplierStatus }) {
  return <Chip size="small" label={STATUSES[status].label} color={STATUSES[status].color} />;
}
