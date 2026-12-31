/** Настройки площадки: форма ответа сервера и пояснения для экрана и журнала. */
export type SettingName = 'min_days' | 'extension_days' | 'min_participants' | 'max_file_mb';
export type PlatformSettings = Record<SettingName | 'version', number>;

export const SETTINGS: Record<SettingName, { title: string; hint: string }> = {
  min_days: {
    title: 'Минимальный срок приёма, дней',
    hint: 'Менеджер не сможет объявить тендер с более коротким приёмом предложений: поставщикам нужно время подготовиться.',
  },
  extension_days: {
    title: 'Порог продления, дней',
    hint: 'Если тендер правят, а до конца приёма осталось меньше этого срока, система потребует продлить приём, чтобы участники успели учесть правку.',
  },
  min_participants: {
    title: 'Минимум участников',
    hint: 'Сколько поставщиков должны подать предложения, чтобы закупка состоялась.',
  },
  max_file_mb: {
    title: 'Наибольший размер файла, МБ',
    hint: 'Файл больше этого размера нельзя приложить ни к тендеру, ни к предложению.',
  },
};

export const SETTING_NAMES = Object.keys(SETTINGS) as SettingName[];
