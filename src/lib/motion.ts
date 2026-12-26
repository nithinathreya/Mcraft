export const MOTION_SPRING = {
  type: "spring" as const,
  stiffness: 380,
  damping: 32,
  mass: 0.8,
};

export const TACTILE_TAP = {
  whileTap: { scale: 0.98 },
  transition: { duration: 0.1 },
};
