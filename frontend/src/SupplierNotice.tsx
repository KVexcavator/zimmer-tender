import type { ReactNode } from 'react';
import { Alert } from '@mui/material';
import type { Supplier } from './supplier';

/** Что значит статус для самого поставщика и что делать дальше. */
export function SupplierNotice({ supplier: { status, decision_reason }, action }: { supplier: Supplier; action?: ReactNode }) {
  const reason = decision_reason || 'не указана';
  switch (status) {
    case 'incomplete': return <Alert severity="info" action={action}>Заполните компанию и БИН, чтобы пройти аккредитацию.</Alert>;
    case 'pending': return <Alert severity="info">Менеджер проверяет профиль.</Alert>;
    case 'rejected': return <Alert severity="warning" action={action}>Причина отказа: {reason}. Исправьте профиль, и он снова уйдёт на проверку.</Alert>;
    case 'blocked': return <Alert severity="error">Профиль заблокирован, изменить его нельзя. Причина: {reason}</Alert>;
    case 'accredited': return <Alert severity="success">Компания проверена и допущена к тендерам. Сейчас ничего делать не нужно.</Alert>;
  }
}
