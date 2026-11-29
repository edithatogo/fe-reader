// Generated from fe_reader_desktop_bridge contracts (ADR-0012 interim until tauri-specta 2.0 GA).
export interface RecentDocumentEntry {
  path: string;
  display_name: string;
  sha256_hex: string;
  page_count: number | null;
}

export interface SemanticOverlayNode {
  id: string;
  page_index: number;
  role: string;
  text: string;
  bbox: { x: number; y: number; width: number; height: number } | null;
  from_struct_tree: boolean;
}

export interface DesktopSearchHit {
  page_index: number;
  snippet: string;
}

export interface DesktopSearchResponse {
  hits: DesktopSearchHit[];
  precise_geometry: boolean;
}

export interface FacadeOperationSpec {
  operation_id: string;
  risk_level: string;
  mutating: boolean;
  summary: string;
}
