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

type Color = 'default' | 'info' | 'success' | 'warning' | 'error';

export const STATUSES: Record<SupplierStatus, { label: string; color: Color }> = {
  incomplete: { label: 'Профиль не заполнен', color: 'default' },
  pending: { label: 'На проверке', color: 'info' },
  accredited: { label: 'Аккредитован', color: 'success' },
  rejected: { label: 'Отклонён', color: 'warning' },
  blocked: { label: 'Заблокирован', color: 'error' },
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
