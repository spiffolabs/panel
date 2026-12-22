import type { ConfigField } from '@/types/api';

export type ConfigFileKind = 'ini' | 'sandbox';

interface LocalizedFieldText {
  label: string;
  description: string;
}

/**
 * Russian copy for every curated INI and SandboxVars field from
 * `backend/src/config_meta.rs`.
 *
 * Keys are normalized to lowercase. INI and SandboxVars share nine curated
 * keys (globalchat, pvp, pvpfirearmdamagemodifier, pvpmeleedamagemodifier,
 * safetycooldowntimer, safetysystem, serverwelcomemessage, showsafety,
 * safetytoggletimer) with identical labels and descriptions, so one key map
 * covers both files. Unknown/dynamic keys are intentionally absent and fall
 * back to the backend-provided text.
 */
const RU_FIELD_TEXT: Record<string, LocalizedFieldText> = {
  // INI
  public: {
    label: 'Публичный сервер',
    description: 'Показывать сервер в общем списке серверов.',
  },
  publicname: {
    label: 'Публичное название',
    description: 'Название, отображаемое в общем списке серверов.',
  },
  publicdescription: {
    label: 'Публичное описание',
    description: 'Описание, отображаемое в списке серверов.',
  },
  defaultport: {
    label: 'Игровой порт',
    description: 'Основной игровой порт UDP/TCP.',
  },
  port: {
    label: 'Игровой порт',
    description: 'Основной игровой порт UDP/TCP.',
  },
  udpport: {
    label: 'UDP-порт',
    description: 'Второй игровой UDP-порт Project Zomboid.',
  },
  steamport1: {
    label: 'Порт Steam 1',
    description: 'Первый дополнительный порт запросов Steam.',
  },
  steamport2: {
    label: 'Порт Steam 2',
    description: 'Второй дополнительный порт запросов Steam.',
  },
  upnpmode: {
    label: 'Режим UPnP',
    description: 'Автоматическое перенаправление портов.',
  },
  pinglimit: {
    label: 'Лимит пинга',
    description: 'Максимальный пинг игрока в миллисекундах.',
  },
  serverplayerid: {
    label: 'ID игрока сервера',
    description: 'Постоянный идентификатор сервера, используемый PZ.',
  },
  map: {
    label: 'Карта',
    description: 'Карта или набор карт, загружаемых сервером.',
  },
  rconport: {
    label: 'Порт RCON',
    description: 'TCP-порт для Source RCON.',
  },
  rconpassword: {
    label: 'Пароль RCON',
    description: 'Пароль, используемый панелью для входа по RCON.',
  },
  password: {
    label: 'Пароль сервера',
    description: 'Пароль для входа игроков. Оставьте пустым для открытого сервера.',
  },
  maxplayers: {
    label: 'Макс. игроков',
    description: 'Максимальное число одновременно подключённых выживших.',
  },
  pauseempty: {
    label: 'Пауза без игроков',
    description: 'Ставить мир на паузу, когда нет игроков онлайн.',
  },
  open: {
    label: 'Открытый сервер',
    description: 'Разрешить новым игрокам входить без приглашения.',
  },
  globalchat: {
    label: 'Глобальный чат',
    description: 'Включить канал глобального чата.',
  },
  chatstreams: {
    label: 'Каналы чата',
    description: 'Каналы чата, включённые на сервере, через точку с запятой.',
  },
  serverwelcomemessage: {
    label: 'Приветственное сообщение',
    description: 'Сообщение, которое видят игроки при подключении.',
  },
  loglocalchat: {
    label: 'Журнал локального чата',
    description: 'Записывать локальный чат в журнал сервера.',
  },
  displayusername: {
    label: 'Показывать имена аккаунтов',
    description: 'Показывать имена учётных записей вместо имён персонажей.',
  },
  showfirstandlastname: {
    label: 'Показывать полные имена',
    description: 'Показывать имя и фамилию в списках игроков.',
  },
  autocreateuserinwhitelist: {
    label: 'Автодобавление в белый список',
    description: 'Автоматически добавлять подключившихся пользователей в белый список.',
  },
  safetysystem: {
    label: 'Система безопасности',
    description: 'Включить систему переключения безопасности PvP.',
  },
  showsafety: {
    label: 'Показывать безопасность',
    description: 'Отображать статус безопасности над головой игрока.',
  },
  safetytoggletimer: {
    label: 'Таймер переключения безопасности',
    description: 'Сколько секунд требуется для переключения безопасности.',
  },
  safetycooldowntimer: {
    label: 'Перезарядка безопасности',
    description: 'Задержка перед повторным переключением безопасности.',
  },
  pvp: {
    label: 'PvP',
    description: 'Разрешить игрокам наносить урон друг другу.',
  },
  pvpmeleedamagemodifier: {
    label: 'Урон PvP в ближнем бою',
    description: 'Множитель урона в ближнем бою по игрокам.',
  },
  pvpfirearmdamagemodifier: {
    label: 'Урон PvP из огнестрела',
    description: 'Множитель урона из огнестрельного оружия по игрокам.',
  },
  spawnpoint: {
    label: 'Точка появления',
    description: 'Координаты появления по умолчанию.',
  },
  workshopitems: {
    label: 'Предметы Workshop',
    description: 'ID предметов Steam Workshop, загружаемых сервером, через запятую.',
  },
  mods: {
    label: 'Моды',
    description: 'ID модов, загружаемых сервером, через точку с запятой.',
  },

  // SandboxVars
  zombies: {
    label: 'Популяция зомби',
    description: 'Общий пресет численности зомби (0 — нет, больше — плотнее).',
  },
  zombiecount: {
    label: 'Количество зомби',
    description: 'Глобальный множитель численности зомби.',
  },
  zombieattractionmultiplication: {
    label: 'Привлекательность зомби',
    description: 'Насколько сильно шум и игроки привлекают зомби.',
  },
  zombieattractionmultipler: {
    label: 'Привлекательность зомби',
    description: 'Насколько сильно шум и игроки привлекают зомби.',
  },
  zombiehealth: {
    label: 'Здоровье зомби',
    description: 'Множитель здоровья зомби.',
  },
  zombiespeed: {
    label: 'Скорость зомби',
    description: 'Множитель скорости передвижения зомби.',
  },
  zombiestrength: {
    label: 'Сила зомби',
    description: 'Множитель силы атаки зомби.',
  },
  zombietoughness: {
    label: 'Живучесть зомби',
    description: 'Насколько трудно убить зомби.',
  },
  zombiecognition: {
    label: 'Сообразительность зомби',
    description: 'Качество поиска пути и восприятия зомби.',
  },
  zombiememory: {
    label: 'Память зомби',
    description: 'Как долго зомби помнят цель.',
  },
  zombiesight: {
    label: 'Зрение зомби',
    description: 'Множитель дальности обзора зомби.',
  },
  zombiehearing: {
    label: 'Слух зомби',
    description: 'Множитель дальности слуха зомби.',
  },
  zombiecrawlers: {
    label: 'Ползающие зомби',
    description: 'Шанс, что зомби будет ползти.',
  },
  zombiefences: {
    label: 'Зомби ломают заборы',
    description: 'Шанс, что зомби разрушат забор.',
  },
  zombielore: {
    label: 'Поведение зомби',
    description: 'Пресет поведения зомби.',
  },
  zombielorespeed: {
    label: 'Скорость по пресету зомби',
    description: 'Модификатор скорости для пресета поведения зомби.',
  },
  lootrespawn: {
    label: 'Возрождение добычи',
    description: 'Как часто в контейнерах появляется новая добыча.',
  },
  lootzombiechance: {
    label: 'Шанс добычи с зомби',
    description: 'Шанс, что убитый зомби оставит добычу.',
  },
  foodlootnew: {
    label: 'Добыча еды',
    description: 'Обилие свежей еды.',
  },
  cannedfoodlootnew: {
    label: 'Добыча консервов',
    description: 'Обилие консервов.',
  },
  weaponlootnew: {
    label: 'Добыча оружия',
    description: 'Обилие оружия.',
  },
  medicallootnew: {
    label: 'Добыча медикаментов',
    description: 'Обилие медицинских припасов.',
  },
  mechanicslootnew: {
    label: 'Добыча механики',
    description: 'Обилие деталей и инструментов.',
  },
  literaturelootnew: {
    label: 'Добыча литературы',
    description: 'Обилие книг и журналов.',
  },
  survivalgearslootnew: {
    label: 'Добыча снаряжения выживания',
    description: 'Обилие снаряжения для выживания.',
  },
  clothinglootnew: {
    label: 'Добыча одежды',
    description: 'Обилие одежды.',
  },
  vehiclepartloot: {
    label: 'Добыча запчастей',
    description: 'Обилие запчастей для транспорта.',
  },
  daylength: {
    label: 'Длина дня',
    description: 'Реальных часов на один игровой день.',
  },
  startyear: {
    label: 'Год начала',
    description: 'Начальный год игры.',
  },
  startmonth: {
    label: 'Месяц начала',
    description: 'Начальный месяц игры (1–12).',
  },
  startday: {
    label: 'День начала',
    description: 'Начальный день месяца в игре.',
  },
  starttime: {
    label: 'Время начала',
    description: 'Начальный час игры (0–23).',
  },
  timesinceapc: {
    label: 'Время с начала апокалипсиса',
    description: 'Игровых часов с начала вспышки.',
  },
  timesinceapocalypse: {
    label: 'Время с начала апокалипсиса',
    description: 'Игровых часов с начала вспышки.',
  },
  temperature: {
    label: 'Температура',
    description: 'Глобальное смещение температуры.',
  },
  rainchance: {
    label: 'Шанс дождя',
    description: 'Вероятность дождя.',
  },
  fogchance: {
    label: 'Шанс тумана',
    description: 'Вероятность тумана.',
  },
  snowchance: {
    label: 'Шанс снега',
    description: 'Вероятность снега.',
  },
  stormchance: {
    label: 'Шанс грозы',
    description: 'Вероятность грозы.',
  },
  watershut: {
    label: 'Отключение воды',
    description: 'Через сколько дней отключат воду (0 — никогда).',
  },
  elecshut: {
    label: 'Отключение электричества',
    description: 'Через сколько дней отключат электричество (0 — никогда).',
  },
  watershutmodifier: {
    label: 'Разброс отключения воды',
    description: 'Случайное отклонение дня отключения воды.',
  },
  elecshutmodifier: {
    label: 'Разброс отключения электричества',
    description: 'Случайное отклонение дня отключения электричества.',
  },
  alarmdecay: {
    label: 'Затухание сигнализаций',
    description: 'Как быстро домашние сигнализации становятся реже.',
  },
  lockedhouses: {
    label: 'Запертые дома',
    description: 'Доля домов, изначально запертых.',
  },
  helicopter: {
    label: 'Событие с вертолётом',
    description: 'Частота метасобытия с вертолётом.',
  },
  metaevent: {
    label: 'Частота метасобытий',
    description: 'Частота метасобытий за пределами экрана.',
  },
  farmingspeed: {
    label: 'Скорость фермерства',
    description: 'Множитель скорости роста культур.',
  },
  farmingyield: {
    label: 'Урожайность',
    description: 'Множитель урожая при сборе.',
  },
  plantresilience: {
    label: 'Стойкость растений',
    description: 'Насколько хорошо культуры переносят болезни и погоду.',
  },
  plantabundance: {
    label: 'Обилие растений',
    description: 'Обилие дикорастущих растений.',
  },
  composttime: {
    label: 'Время компоста',
    description: 'Сколько часов нужно для создания компоста.',
  },
  farming: {
    label: 'Фермерство включено',
    description: 'Включить фермерство и рост культур.',
  },
  meleedamagemultiplier: {
    label: 'Урон в ближнем бою',
    description: 'Глобальный множитель урона в ближнем бою.',
  },
  firearmdamagemultiplier: {
    label: 'Урон огнестрела',
    description: 'Глобальный множитель урона огнестрельного оружия.',
  },
  firearmnoisemultiplier: {
    label: 'Шум огнестрела',
    description: 'Насколько далеко выстрелы привлекают зомби.',
  },
  gunrecoil: {
    label: 'Отдача оружия',
    description: 'Множитель отдачи огнестрельного оружия.',
  },
  ammoloot: {
    label: 'Добыча патронов',
    description: 'Обилие боеприпасов.',
  },
  meleeweaponloot: {
    label: 'Добыча оружия ближнего боя',
    description: 'Обилие оружия ближнего боя.',
  },
  firearmloot: {
    label: 'Добыча огнестрела',
    description: 'Обилие огнестрельного оружия.',
  },
  vehiclespawn: {
    label: 'Появление транспорта',
    description: 'Множитель частоты появления транспорта.',
  },
  vehicleeasyuse: {
    label: 'Упрощённое управление транспортом',
    description: 'Транспорт проще в управлении и запуске.',
  },
  vehiclegasconsumption: {
    label: 'Расход топлива',
    description: 'Множитель расхода топлива транспортом.',
  },
  vehicledamage: {
    label: 'Урон транспорту',
    description: 'Множитель урона при столкновениях.',
  },
  caralarm: {
    label: 'Шанс сигнализации',
    description: 'Шанс, что автомобиль сработает сигнализацией.',
  },
};

function normalizeConfigKey(key: string): string {
  return key.trim().toLowerCase();
}

/**
 * Returns a copy of the field with localized label/description when the
 * active locale is Russian and the key is curated. Unknown keys and English
 * (and any other locale) keep the backend text untouched.
 *
 * `kind` is accepted for call-site symmetry with INI/SandboxVars; the curated
 * shared keys are identical in both files so no file-specific lookup is
 * needed today.
 */
export function localizeConfigField(
  field: ConfigField,
  locale: string,
  kind?: ConfigFileKind,
): ConfigField {
  void kind;
  if (!locale.toLowerCase().startsWith('ru')) return field;
  const text = RU_FIELD_TEXT[normalizeConfigKey(field.key)];
  if (!text) return field;
  return { ...field, label: text.label, description: text.description };
}
