import React from "react";

interface ResponsiveScrollTableProps {
  children: React.ReactNode;
  className?: string;
}

/**
 * Wraps wide data tables with edge-to-edge horizontal scrolling on phones and
 * a subtle right-edge scroll hint fade.
 */
export const ResponsiveScrollTable: React.FC<ResponsiveScrollTableProps> = ({
  children,
  className = "",
}) => {
  return (
    <div className={`relative -mx-3 sm:mx-0 ${className}`}>
      <div className="overflow-x-auto px-3 sm:px-0">{children}</div>
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-y-0 right-0 w-5 bg-gradient-to-l from-[var(--bg-surface)] to-transparent sm:hidden"
      />
    </div>
  );
};
