export type ObjectiveKind = "check" | "counter" | "gauge";

export interface CostLine {
  label: string;
  qty: number;
}

export interface ObjectiveView {
  id: string;
  label: string;
  kind: ObjectiveKind;
  value: number;
  target: number | null;
  costs: CostLine[];
  groupId: string | null;
  groupLabel: string | null;
}

export interface Fraction {
  done: number;
  total: number;
}

export interface VariantStageProgress {
  variantId: string;
  progress: Fraction;
  objectives: ObjectiveView[];
}

export interface StageView {
  id: string;
  label: string;
  locked: boolean;
  perVariant: VariantStageProgress[];
}

export interface VariantSummary {
  id: string;
  label: string;
}

export interface TrackerView {
  id: string;
  packId: string;
  variants: VariantSummary[];
  stages: StageView[];
}

export interface PackSummary {
  id: string;
  name: string;
}

export interface VariantOption {
  id: string;
  label: string;
}

export interface TrackerSummary {
  id: string;
  packId: string;
  name: string;
  createdAt: string;
}
