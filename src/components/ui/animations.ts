/**
 * Shared animation variants and spring presets for Motion components
 */

export const springPresets = {
	gentle: { type: "spring", stiffness: 300, damping: 25 } as const,
	bouncy: { type: "spring", stiffness: 400, damping: 17 } as const,
	snappy: { type: "spring", stiffness: 500, damping: 30 } as const,
};

export const EASE_DRAWER = [0.32, 0.72, 0, 1] as const;
export const EASE_OUT_QUINT = [0.22, 1, 0.36, 1] as const;
export const SPRING_SMOOTH_EASING =
	"linear(0, 0.054, 0.17, 0.305, 0.435, 0.552, 0.65, 0.731, 0.795, 0.845, 0.884, 0.913, 0.936, 0.953, 0.965, 0.975, 0.981, 0.986, 0.99, 0.993, 1)";
export const SPRING_SMOOTH_DURATION_MS = 250;
export const FEEDBACK_REVERT_MS = 1500;
