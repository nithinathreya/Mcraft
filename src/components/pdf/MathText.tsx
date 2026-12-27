import React, { useMemo } from "react";
import { renderPdfMathHtml } from "./pdfMathFormat";

interface MathTextProps {
  text: string;
  className?: string;
}

/**
 * Lightweight KaTeX-enabled text renderer reusing `renderPdfMathHtml`.
 * Renders plain prose as a normal text node and renders explicit LaTeX
 * (`$...$`, `$$...$$`, `\frac`, `\sqrt`, etc.) or PDF math fragments with KaTeX.
 */
export const MathText: React.FC<MathTextProps> = React.memo(({ text, className }) => {
  const mathHtml = useMemo(() => renderPdfMathHtml(text), [text]);
  if (!mathHtml) {
    return className ? <span className={className}>{text}</span> : <>{text}</>;
  }
  return (
    <span
      className={className}
      dangerouslySetInnerHTML={{ __html: mathHtml }}
    />
  );
});
MathText.displayName = "MathText";
