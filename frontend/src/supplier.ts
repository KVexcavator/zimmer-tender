import type { Tone } from './theme';

export type SupplierStatus = 'incomplete' | 'pending' | 'accredited' | 'rejected' | 'blocked';

export type Supplier = {
  id: number;
  name: string | null;
  bin: string | null;
  address: string;
  phone: string;
  contact_person: string;
  status: SupplierStatus;
  decision_reason: string | null;
  user_name: string;
  user_email: string;
};

export const STATUSES: Record<SupplierStatus, { label: string; tone: Tone }> = {
  incomplete: { label: 'Профиль не заполнен', tone: 'neutral' },
  pending: { label: 'На проверке', tone: 'info' },
  accredited: { label: 'Аккредитован', tone: 'success' },
  rejected: { label: 'Отклонён', tone: 'warning' },
  blocked: { label: 'Заблокирован', tone: 'error' },
};

export type Decision = { status: SupplierStatus; label: string; color: 'success' | 'warning' | 'error' };

/** Решения менеджера, которые сервер примет для текущего статуса. */
export const DECISIONS: Record<SupplierStatus, Decision[]> = {
  incomplete: [],
  pending: [
    { status: 'accredited', label: 'Аккредитовать', color: 'success' },
    { status: 'rejected', label: 'Отклонить', color: 'warning' },
  ],
  accredited: [{ status: 'blocked', label: 'Заблокировать', color: 'error' }],
  rejected: [],
  blocked: [{ status: 'accredited', label: 'Разблокировать', color: 'success' }],
};
