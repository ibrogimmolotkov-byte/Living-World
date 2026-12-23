import { z } from "zod";

export const ClockSpeedSchema = z.union([
  z.literal(0),
  z.literal(1),
  z.literal(2),
  z.literal(5),
  z.literal(10),
]);

export type ClockSpeed = z.infer<typeof ClockSpeedSchema>;

export const WorldClockSchema = z.object({
  currentDate: z.string(),
  currentTime: z.string(),
  isoTimestamp: z.string(),
  speed: ClockSpeedSchema,
  paused: z.boolean(),
  dayOfYear: z.number().int().optional(),
});

export type WorldClock = z.infer<typeof WorldClockSchema>;

export const UpdateClockRequestSchema = z.object({
  speed: ClockSpeedSchema,
});

export type UpdateClockRequest = z.infer<typeof UpdateClockRequestSchema>;
