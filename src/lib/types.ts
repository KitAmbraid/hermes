export type ObjectiveKind = "check" | "counter" | "gauge";

export interface CostLine {
  label: string;
  qty: number;
  /** Where to get it, as "Region - Zone - Aetheryte". */
  source: string | null;
  note: string | null;
}

/** Costs paid once for a whole stage (groupId null) or for one group of a stage. */
export interface MaterialGroup {
  groupId: string | null;
  groupLabel: string | null;
  costs: CostLine[];
}

export interface ObjectiveView {
  id: string;
  label: string;
  kind: ObjectiveKind;
  value: number;
  target: number | null;
  source: string | null;
  note: string | null;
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
  /** Locked until this variant completes the stage it requires. */
  locked: boolean;
  progress: Fraction;
  objectives: ObjectiveView[];
}

export interface StageView {
  id: string;
  label: string;
  /** True when the stage is locked for every variant. */
  locked: boolean;
  perVariant: VariantStageProgress[];
  materials: MaterialGroup[];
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
  game: string;
  version: number;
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
  variantCount: number;
  percentDone: number | null;
  packMissing: boolean;
}
