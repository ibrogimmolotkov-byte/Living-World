import { z } from "zod";
import { WorldClockSchema } from "./clock.js";
import { GridCoordSchema, PlayerStateSchema } from "./player.js";

export const NpcActivitySchema = z.enum([
  "Idle",
  "Walking",
  "Working",
  "Resting",
  "Eating",
  "Socializing",
  "Sleeping",
]);

export type NpcActivity = z.infer<typeof NpcActivitySchema>;

export const NpcGenderSchema = z.enum(["male", "female"]);
export type NpcGender = z.infer<typeof NpcGenderSchema>;

export const NpcPersonalitySchema = z.object({
  sociability: z.number(),
  bravery: z.number(),
  kindness: z.number(),
  aggression: z.number(),
  responsibility: z.number(),
  curiosity: z.number(),
  trustfulness: z.number(),
  diligence: z.number(),
  // Stage 2.1 extended stable traits (optional for Stage 2.0 compatibility)
  shyness: z.number().optional(),
  honesty: z.number().optional(),
  patience: z.number().optional(),
  ambition: z.number().optional(),
  empathy: z.number().optional(),
});

export type NpcPersonality = z.infer<typeof NpcPersonalitySchema>;

export const PsychologicalProfileSchema = z.object({
  selfEsteem: z.number(),
  confidence: z.number(),
  emotionalStability: z.number(),
  riskTolerance: z.number(),
  needForRecognition: z.number(),
  needForBelonging: z.number(),
  independence: z.number(),
  criticismSensitivity: z.number(),
});

export type PsychologicalProfile = z.infer<typeof PsychologicalProfileSchema>;

export const EmotionalStateSchema = z.object({
  joy: z.number(),
  sadness: z.number(),
  fear: z.number(),
  anger: z.number(),
  anxiety: z.number(),
  stress: z.number(),
  loneliness: z.number(),
  contentment: z.number(),
});

export type EmotionalState = z.infer<typeof EmotionalStateSchema>;

export const PersonalityChangeRecordSchema = z.object({
  id: z.string(),
  worldTime: z.string(),
  traitName: z.string(),
  oldValue: z.number(),
  newValue: z.number(),
  delta: z.number(),
  reason: z.string(),
  persisted: z.boolean().optional(),
});

export type PersonalityChangeRecord = z.infer<typeof PersonalityChangeRecordSchema>;

export const NpcIdentitySchema = z.object({
  birthDate: z.string().optional(),
  birthplace: z.string().optional(),
  familyBackground: z.string().optional(),
  socialStanding: z.string().optional(),
  education: z.string().optional(),
  lifeExperience: z.string().optional(),
  childhoodMemories: z.array(z.string()).optional(),
  habits: z.array(z.string()).optional(),
  preferences: z.array(z.string()).optional(),
  beliefs: z.array(z.string()).optional(),
  personalGoals: z.array(z.string()).optional(),
  lifeAmbitions: z.array(z.string()).optional(),
});

export type NpcIdentity = z.infer<typeof NpcIdentitySchema>;

export const AutobiographyEntrySchema = z.object({
  id: z.string(),
  worldTime: z.string(),
  category: z.string(),
  title: z.string(),
  description: z.string(),
  relatedNpcId: z.string().nullable().optional(),
  significance: z.number(),
  persisted: z.boolean().optional(),
});

export type AutobiographyEntry = z.infer<typeof AutobiographyEntrySchema>;

export const NpcNeedsSchema = z.object({
  hunger: z.number(),
  thirst: z.number(),
  sleep: z.number(),
  rest: z.number(),
  safety: z.number(),
  social: z.number(),
  belonging: z.number(),
});

export type NpcNeeds = z.infer<typeof NpcNeedsSchema>;

export const MemoryEntrySchema = z.object({
  id: z.string(),
  worldTime: z.string(),
  category: z.string(),
  summary: z.string(),
  otherNpcId: z.string().nullable().optional(),
  importance: z.number(),
  emotionalImpact: z.number(),
  persisted: z.boolean().optional(),
  // Stage 2.1 multi-layer memory metadata
  layer: z.string().optional(),
  tags: z.array(z.string()).optional(),
  location: z.string().nullable().optional(),
  strength: z.number().optional(),
  reinforcementCount: z.number().int().optional(),
  lastRecalledTime: z.string().nullable().optional(),
});

export type MemoryEntry = z.infer<typeof MemoryEntrySchema>;

export const RelationshipHistoryEntrySchema = z.object({
  worldTime: z.string(),
  summary: z.string(),
  trustDelta: z.number(),
  friendshipDelta: z.number(),
});

export const RelationshipMetricsSchema = z.object({
  friendship: z.number().optional(),
  affection: z.number().optional(),
  respect: z.number().optional(),
  attraction: z.number().optional(),
  fear: z.number().optional(),
  dislike: z.number().optional(),
  resentment: z.number().optional(),
  rivalry: z.number().optional(),
  loyalty: z.number().optional(),
  gratitude: z.number().optional(),
  jealousy: z.number().optional(),
  hostility: z.number().optional(),
});

export const RelationshipSchema = z.object({
  targetNpcId: z.string(),
  targetName: z.string(),
  affinity: z.number(),
  trust: z.number(),
  familiarity: z.number(),
  kind: z.string(),
  lastInteractionTime: z.string().nullable().optional(),
  metrics: RelationshipMetricsSchema.optional(),
  interactionCount: z.number().int().optional(),
  history: z.array(RelationshipHistoryEntrySchema).optional(),
});

export const NpcReputationProfileSchema = z.object({
  personalReputation: z.number(),
  acquaintanceReputation: z.number(),
  professionalReputation: z.number(),
  publicReputation: z.number(),
  knownDeeds: z.array(z.string()).optional(),
});

export type NpcReputationProfile = z.infer<typeof NpcReputationProfileSchema>;

export const NpcInformationItemSchema = z.object({
  id: z.string(),
  npcId: z.string(),
  eventId: z.string().nullable().optional(),
  subjectNpcId: z.string().nullable().optional(),
  subjectName: z.string().optional(),
  topic: z.string(),
  content: z.string(),
  sourceKind: z.string(),
  receivedFromNpcId: z.string().nullable().optional(),
  receivedFromName: z.string().nullable().optional(),
  receivedAt: z.string(),
  reliability: z.number(),
  transmissionCount: z.number().int().optional(),
  distortionLevel: z.number().optional(),
  emotionalTone: z.number().optional(),
  verificationStatus: z.string().optional(),
  isEyewitness: z.boolean().optional(),
});

export type NpcInformationItem = z.infer<typeof NpcInformationItemSchema>;

export const SocialInteractionRecordSchema = z.object({
  id: z.string(),
  initiatorId: z.string(),
  initiatorName: z.string(),
  recipientId: z.string(),
  recipientName: z.string(),
  kind: z.string(),
  reason: z.string(),
  context: z.string(),
  worldTime: z.string(),
  locationName: z.string(),
  outcome: z.string(),
  summary: z.string(),
  initiatorTrustDelta: z.number().optional(),
  recipientTrustDelta: z.number().optional(),
  initiatorFriendshipDelta: z.number().optional(),
  recipientFriendshipDelta: z.number().optional(),
});

export type SocialInteractionRecord = z.infer<typeof SocialInteractionRecordSchema>;

export const NpcGroupMembershipViewSchema = z.object({
  groupId: z.string(),
  groupName: z.string(),
  kind: z.string(),
  isLeader: z.boolean(),
  leaderName: z.string().nullable().optional(),
  memberCount: z.number().int(),
  cohesion: z.number(),
  sharedInterests: z.array(z.string()).optional(),
});

export type NpcGroupMembershipView = z.infer<typeof NpcGroupMembershipViewSchema>;

export type Relationship = z.infer<typeof RelationshipSchema>;

export const ScheduleSlotSchema = z.object({
  startHour: z.number().int().min(0).max(23),
  endHour: z.number().int().min(0).max(23),
  target: GridCoordSchema,
  activity: NpcActivitySchema,
  label: z.string(),
});

export type ScheduleSlot = z.infer<typeof ScheduleSlotSchema>;

// Stage 2.3.4: retain the Rust daily-life summaries rather than stripping them
// during Zod parsing of snapshots and websocket deltas. Null/absent are legacy-safe.
export const WorkProfileSummarySchema = z.object({
  profession: z.enum(["baker", "blacksmith", "apothecary", "tavernKeeper", "merchant", "garrisonGuard", "townClerk", "physician", "schoolteacher", "carpenter", "boatman", "courier", "lanternLighter", "laborer"]),
  roleTitle: z.string(),
  workplaceName: z.string(),
  workplaceDistrict: z.string(),
  shiftLabel: z.string(),
  shiftStartHour: z.number().int().min(0).max(23),
  shiftEndHour: z.number().int().min(0).max(23),
  workFatigue: z.number().finite().min(0).max(100),
  dutiesCompletedToday: z.number().int().nonnegative(),
  dutiesTotalToday: z.number().int().nonnegative(),
  shiftsCompletedTotal: z.number().int().nonnegative(),
  activeDutyTitle: z.string().nullish(),
  primarySkillName: z.string(),
  primarySkillLevel: z.number().finite().min(0).max(100),
  primarySkillTier: z.enum(["novice", "apprentice", "journeyman", "artisan", "master"]),
});
export type WorkProfileSummary = z.infer<typeof WorkProfileSummarySchema>;

export const DailyPlanSummarySchema = z.object({
  planDate: z.string(),
  focusTheme: z.string(),
  totalBlocks: z.number().int().nonnegative(),
  completedBlocks: z.number().int().nonnegative(),
  rebuiltCount: z.number().int().nonnegative(),
  activeBlockKind: z.enum(["morningRoutine", "workShift", "workBreak", "personalErrand", "socialMeeting", "meaningfulLeisure", "eveningRest", "nightSleep"]).nullish(),
  activeBlockTitle: z.string().nullish(),
  nextBlockTitle: z.string().nullish(),
  nextBlockHour: z.number().int().min(0).max(23).nullish(),
  adaptationCount: z.number().int().min(0).max(6).optional(),
  lastAdaptationReason: z.string().nullish(),
  preferredLeisureStyle: z.enum(["socialTavern", "scenicWalk", "quietSolitude"]).optional(),
});
export type DailyPlanSummary = z.infer<typeof DailyPlanSummarySchema>;

export const NpcStateSchema = z.object({
  id: z.string().uuid(),
  name: z.string(),
  role: z.string(),
  positionX: z.number(),
  positionY: z.number(),
  currentActivity: NpcActivitySchema,
  destinationX: z.number().nullable(),
  destinationY: z.number().nullable(),
  appearanceSeed: z.number().int().nonnegative().optional(),
  // Stage 2.0 Living World Simulation fields (optional for Stage 1 compatibility)
  firstName: z.string().optional(),
  lastName: z.string().optional(),
  age: z.number().int().optional(),
  gender: NpcGenderSchema.optional(),
  biography: z.string().optional(),
  appearanceSummary: z.string().optional(),
  homeName: z.string().optional(),
  workplaceName: z.string().optional(),
  personality: NpcPersonalitySchema.optional(),
  needs: NpcNeedsSchema.optional(),
  currentGoal: z.string().optional(),
  mood: z.number().optional(),
  recentMemories: z.array(MemoryEntrySchema).optional(),
  relationships: z.array(RelationshipSchema).optional(),
  schedule: z.array(ScheduleSlotSchema).optional(),
  // Stage 2.1 Deep NPC Personality, Identity & Human Memory System
  identity: NpcIdentitySchema.optional(),
  psychologicalProfile: PsychologicalProfileSchema.optional(),
  emotionalState: EmotionalStateSchema.optional(),
  personalityHistory: z.array(PersonalityChangeRecordSchema).optional(),
  autobiography: z.array(AutobiographyEntrySchema).optional(),
  semanticMemories: z.array(MemoryEntrySchema).optional(),
  proceduralMemories: z.array(MemoryEntrySchema).optional(),
  // Stage 2.2 Relationship & Communication System
  reputation: NpcReputationProfileSchema.optional(),
  knownInformation: z.array(NpcInformationItemSchema).optional(),
  recentInteractions: z.array(SocialInteractionRecordSchema).optional(),
  socialGroups: z.array(NpcGroupMembershipViewSchema).optional(),
  workSummary: WorkProfileSummarySchema.nullish(),
  dailyPlanSummary: DailyPlanSummarySchema.nullish(),
});

export type NpcState = z.infer<typeof NpcStateSchema>;

export const WorldMetadataSchema = z.object({
  id: z.string().uuid(),
  name: z.string(),
  universe: z.string(),
  location: z.string(),
  startDate: z.string(),
  mapWidth: z.number().int().positive(),
  mapHeight: z.number().int().positive(),
  createdAt: z.string(),
  updatedAt: z.string(),
});

export type WorldMetadata = z.infer<typeof WorldMetadataSchema>;

export const WorldStateSchema = z.object({
  worldId: z.string().uuid(),
  clock: WorldClockSchema,
  player: PlayerStateSchema,
  npcs: z.array(NpcStateSchema),
  revision: z.number().int().nonnegative(),
  lastSavedAt: z.string().nullable().optional(),
});

export type WorldState = z.infer<typeof WorldStateSchema>;

export const CreateWorldRequestSchema = z.object({
  name: z.string().min(1).max(120).optional(),
  playerName: z.string().min(1).max(60).optional(),
  startDate: z.string().optional(),
  mapWidth: z.number().int().min(16).max(160).optional(),
  mapHeight: z.number().int().min(16).max(160).optional(),
});

export type CreateWorldRequest = z.infer<typeof CreateWorldRequestSchema>;

export const SaveWorldRequestSchema = z.object({
  expectedRevision: z.number().int().nonnegative().optional(),
});

export type SaveWorldRequest = z.infer<typeof SaveWorldRequestSchema>;

export const SaveWorldResponseSchema = z.object({
  snapshotId: z.string().uuid(),
  worldId: z.string().uuid(),
  revision: z.number().int().nonnegative(),
  savedAt: z.string(),
});

export type SaveWorldResponse = z.infer<typeof SaveWorldResponseSchema>;

export const HealthResponseSchema = z.object({
  status: z.string(),
  database: z.string(),
  version: z.string(),
});

export type HealthResponse = z.infer<typeof HealthResponseSchema>;
