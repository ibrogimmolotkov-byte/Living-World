const ROLE_RU: Record<string, string> = {
  baker: "Пекарь",
  "bakery assistant": "Помощница пекаря",
  blacksmith: "Кузнец",
  apothecary: "Аптекарь",
  "tavern keeper": "Трактирщик",
  "cloth merchant": "Торговка тканями",
  "produce vendor": "Торговец овощами",
  "spice merchant": "Торговка пряностями",
  "garrison guard": "Страж Гарнизона",
  "garrison quartermaster": "Интендант Гарнизона",
  "gate watchman": "Дозорный ворот",
  "town clerk": "Городской писарь",
  physician: "Врач",
  schoolteacher: "Учительница",
  carpenter: "Плотник",
  florist: "Цветочница",
  "canal boatman": "Лодочник канала",
  courier: "Курьер",
  "lantern lighter": "Фонарщик",
  herbalist: "Травница",
};

const ACTIVITY_RU: Record<string, string> = {
  idle: "Спокойно стоит",
  walking: "Идёт по улице",
  working: "Работает",
  resting: "Отдыхает",
  sleeping: "Спит",
  socializing: "Общается с жителями",
  talking: "Разговаривает",
  patrolling: "Патрулирует район",
  shopping: "На рынке",
  eating: "Обедает",
};

const KIND_RU: Record<string, string> = {
  house: "Жилой дом",
  shop: "Лавка / Мастерская",
  civic: "Городское здание",
  wall_maria: "Стена Мария",
  wall_tower: "Сторожевая башня",
  outer_gate: "Внешние ворота",
  inner_gate: "Внутренние ворота",
  market_stall: "Торговый прилавок",
  fountain: "Городской фонтан",
  tree: "Дерево",
  lamp: "Уличный фонарь",
  bridge: "Каменный мост",
};

const RELATIONSHIP_KIND_RU: Record<string, string> = {
  stranger: "Незнакомец",
  acquaintance: "Знакомый",
  colleague: "Коллега",
  neighbor: "Сосед",
  friend: "Друг",
  rival: "Соперник",
  family: "Семья",
};

const SOCIAL_STANDING_RU: Record<string, string> = {
  destitute: "Нуждающийся",
  workingclass: "Рабочий",
  artisan: "Ремесленник",
  merchant: "Купеческое сословие",
  garrison: "Гарнизон",
  notable: "Уважаемый горожанин",
};

const FAMILY_BACKGROUND_RU: Record<string, string> = {
  poor: "Бедная семья",
  modest: "Скромная семья",
  artisanguild: "Ремесленная династия",
  military: "Военная семья",
  prosperous: "Зажиточная семья",
};

const MEMORY_LAYER_RU: Record<string, string> = {
  episodic: "Эпизод",
  semantic: "Знание",
  emotional: "Эмоция",
  procedural: "Навык",
  social: "Соц.",
};

export const NEED_LABELS_RU: Record<string, string> = {
  hunger: "Сытость",
  thirst: "Жажда",
  sleep: "Сон",
  rest: "Отдых",
  safety: "Безопасность",
  social: "Общение",
  belonging: "Принадлежность",
};

export const TRAIT_LABELS_RU: Record<string, string> = {
  sociability: "Общительность",
  bravery: "Смелость",
  kindness: "Доброта",
  aggression: "Агрессия",
  responsibility: "Ответственность",
  curiosity: "Любопытство",
  trustfulness: "Доверчивость",
  diligence: "Трудолюбие",
  shyness: "Застенчивость",
  honesty: "Честность",
  patience: "Терпеливость",
  ambition: "Амбициозность",
  empathy: "Эмпатия",
};

export const PSYCH_LABELS_RU: Record<string, string> = {
  selfEsteem: "Самооценка",
  confidence: "Уверенность",
  emotionalStability: "Устойчивость",
  riskTolerance: "Склонность к риску",
  needForRecognition: "Признание",
  needForBelonging: "Принадлежность",
  independence: "Независимость",
  criticismSensitivity: "Ранимость",
};

export const EMOTION_LABELS_RU: Record<string, string> = {
  joy: "Радость",
  contentment: "Спокойствие",
  sadness: "Грусть",
  fear: "Страх",
  anger: "Злость",
  anxiety: "Тревога",
  stress: "Стресс",
  loneliness: "Одиночество",
};

export function translateRole(role?: string): string {
  if (!role) return "Житель Сигансины";
  return ROLE_RU[role.toLowerCase()] ?? role;
}

export function translateActivity(activity?: string): string {
  if (!activity) return "Спокойно стоит";
  return ACTIVITY_RU[activity.toLowerCase()] ?? activity;
}

export function translateObjectKind(kind?: string): string {
  if (!kind) return "Объект";
  return KIND_RU[kind.toLowerCase()] ?? kind;
}

export function translateRelationshipKind(kind?: string): string {
  if (!kind) return "Знакомый";
  return RELATIONSHIP_KIND_RU[kind.toLowerCase()] ?? kind;
}

export function translateSocialStanding(standing?: string): string {
  if (!standing) return "Горожанин";
  return SOCIAL_STANDING_RU[standing.toLowerCase()] ?? standing;
}

export function translateFamilyBackground(bg?: string): string {
  if (!bg) return "Скромная семья";
  return FAMILY_BACKGROUND_RU[bg.toLowerCase()] ?? bg;
}

export function translateMemoryLayer(layer?: string): string {
  if (!layer) return "Эпизод";
  return MEMORY_LAYER_RU[layer.toLowerCase()] ?? layer;
}

// --- Stage 2.2 Social System Russian Localization ---
export const RELATIONSHIP_METRIC_LABELS_RU: Record<string, string> = {
  friendship: "Дружба",
  affection: "Симпатия",
  respect: "Уважение",
  attraction: "Привязанность",
  loyalty: "Преданность",
  gratitude: "Благодарность",
  fear: "Страх",
  dislike: "Неприязнь",
  resentment: "Обида",
  rivalry: "Соперничество",
  jealousy: "Ревность",
  hostility: "Враждебность",
};

const INFO_SOURCE_RU: Record<string, string> = {
  personalobservation: "Личное наблюдение",
  eyewitnessaccount: "Рассказ очевидца",
  acquaintancereport: "От знакомого",
  rumor: "Слух",
  publicevent: "Общественное событие",
  professionalchannel: "Служебный канал",
};

const VERIFICATION_STATUS_RU: Record<string, string> = {
  unverified: "Не проверено",
  doubtful: "Под сомнением",
  verified: "Подтверждено",
  refuted: "Опровергнуто",
};

const GROUP_KIND_RU: Record<string, string> = {
  friendscircle: "Круг друзей",
  interestgroup: "Группа по интересам",
  professionalcircle: "Профессиональный круг",
  neighborhoodcommunity: "Соседское сообщество",
  mutualaidgroup: "Группа взаимопомощи",
  rivalfaction: "Соперничающая группа",
};

const INTERACTION_KIND_RU: Record<string, string> = {
  greeting: "Приветствие",
  smalltalk: "Беседа",
  deepconversation: "Разговор по душам",
  sharingnews: "Обмен новостями",
  askingforhelp: "Просьба о помощи",
  offeringhelp: "Помощь",
  compliment: "Комплимент",
  criticism: "Критика",
  argument: "Спор",
  apology: "Извинение",
  reconciliation: "Примирение",
  joke: "Шутка",
  comfort: "Утешение",
  invitation: "Приглашение",
  refusal: "Отказ",
  gossip: "Сплетни",
  promise: "Обещание",
  betrayal: "Предательство",
  cooperation: "Сотрудничество",
  conflict: "Конфликт",
};

export function translateInfoSource(src?: string): string {
  if (!src) return "Неизвестно";
  return INFO_SOURCE_RU[src.toLowerCase()] ?? src;
}

export function translateVerificationStatus(status?: string): string {
  if (!status) return "Не проверено";
  return VERIFICATION_STATUS_RU[status.toLowerCase()] ?? status;
}

export function translateGroupKind(kind?: string): string {
  if (!kind) return "Сообщество";
  return GROUP_KIND_RU[kind.toLowerCase()] ?? kind;
}

export function translateInteractionKind(kind?: string): string {
  if (!kind) return "Общение";
  return INTERACTION_KIND_RU[kind.toLowerCase()] ?? kind;
}

export function reputationTierLabelRu(score: number): string {
  if (score >= 55) return "Высокое уважение";
  if (score >= 20) return "Доброе имя";
  if (score >= -15) return "Нейтральная";
  if (score >= -45) return "Сомнительная";
  return "Дурная слава";
}
