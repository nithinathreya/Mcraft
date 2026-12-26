import React from "react";

interface SurfaceCardProps extends React.HTMLAttributes<HTMLDivElement> {
  elevated?: boolean;
  interactive?: boolean;
}

export const SurfaceCard: React.FC<SurfaceCardProps> = ({
  elevated = false,
  interactive = false,
  className = "",
  children,
  ...props
}) => {
  return (
    <div
      className={[
        "rounded-[var(--radius-lg)] border border-[var(--border-subtle)]",
        elevated
          ? "bg-[var(--bg-elevated)] shadow-[var(--shadow-sm)]"
          : "bg-[var(--bg-surface)]",
        interactive
          ? "transition-colors duration-150 ease-out hover:border-[var(--border-default)] hover:bg-[var(--bg-elevated)]"
          : "",
        className,
      ].join(" ")}
      {...props}
    >
      {children}
    </div>
  );
};
