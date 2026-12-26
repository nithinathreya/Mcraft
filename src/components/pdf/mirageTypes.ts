export interface MirageBBox {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface MirageLayoutBlock {
  id: string;
  reading_order: number;
  column_index: number;
  block_type:
    | "heading"
    | "prose"
    | "equation_display"
    | "table"
    | "figure"
    | "caption"
    | "question"
    | "option"
    | "header_footer"
    | "watermark"
    | string;
  bbox: MirageBBox;
  raw_text: string;
  katex_markdown: string;
  plain_clean_text: string;
  script: string;
  ocr_engine: string;
  confidence: number;
  figure_crop_data_url?: string | null;
  suppressed?: boolean;
}

export interface MiragePageDocument {
  schema_version: number;
  pdf_hash: string;
  page_number: number;
  page_width_px: number;
  page_height_px: number;
  column_count: number;
  engine_chain: string;
  elapsed_ms: number;
  math_block_count: number;
  figure_count: number;
  suppressed_watermark_count: number;
  blocks: MirageLayoutBlock[];
}

export interface MirageRuntimeStatus {
  mirage_available: boolean;
  python_path?: string | null;
  cactus_version?: string | null;
  model_cached: boolean;
  model_size_mb?: number | null;
  telemetry_disabled: boolean;
  pdftoppm_available?: boolean;
  pdftoppm_path?: string | null;
}
