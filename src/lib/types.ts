export type ObjectiveKind = "check" | "counter";

/** A variants pack is a stage × variant grid; a kanban pack is stages only, shown as a board. */
export type PackType = "variants" | "kanban";

export interface CostLine {
  label: string;
  qty: number;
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
  /** Locked until this variant completes every stage it requires. */
  locked: boolean;
  /** Names of the required stages not completed yet; empty when unlocked. */
  missing: string[];
  /** Some step has a value above zero. */
  started: boolean;
  /** The variant skips this stage: no steps, and nothing to show. */
  skipped: boolean;
  progress: Fraction;
  objectives: ObjectiveView[];
  /** Groups the user left open for this variant; every other group is closed. */
  openGroups: string[];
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
  packType: PackType;
  variants: VariantSummary[];
  stages: StageView[];
  /** Free-text notes by stage id. */
  notes: Record<string, string>;
}

export interface PackSummary {
  id: string;
  name: string;
  game: string;
  version: number;
  packType: PackType;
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
  /** Null when the pack is not installed. */
  packType: PackType | null;
}

export interface Problem {
  message: string;
  hint: string | null;
  /** 1-based; 0 means no location. */
  line: number;
  column: number;
  path: string;
}

export type PackEntry =
  | {
      status: "loaded";
      fileName: string;
      id: string;
      name: string;
      game: string;
      version: number;
      variantCount: number;
      stageCount: number;
      trackerCount: number;
    }
  | {
      status: "failed";
      fileName: string;
      problems: Problem[];
      declaredId: string | null;
    };

export interface PackLibrary {
  dir: string;
  entries: PackEntry[];
}

export interface StepRef {
  stage: string;
  group: string | null;
  step: string;
}

export interface StepChange {
  before: StepRef;
  after: StepRef;
  targetBefore: number | null;
  targetAfter: number | null;
}

export interface PackDiff {
  stepsAdded: StepRef[];
  stepsChanged: StepChange[];
  stepsRemoved: StepRef[];
  stagesAdded: string[];
  stagesRemoved: string[];
  variantsAdded: string[];
  variantsRemoved: string[];
  lockingChanged: string[];
  cosmeticChanged: boolean;
}

export type ChangeKind = "new" | "back" | "changed" | "gone" | "broken" | "failed";

export interface PackChange {
  packId: string | null;
  /** Pack name, or the file name for a failed file. */
  name: string;
  fileName: string;
  kind: ChangeKind;
  trackerCount: number;
  diff: PackDiff | null;
  /** Why the file fails to load; set for broken and failed, empty otherwise. */
  problems: Problem[];
  needsConfirm: boolean;
}

export type ReloadOutcome =
  | { status: "applied"; changes: PackChange[] }
  | { status: "needsConfirm"; token: string; changes: PackChange[] };

export interface PackDetails {
  id: string;
  name: string;
  game: string;
  version: number;
  stageNames: string[];
  variantIds: string[];
}

export interface FileInfo {
  fileName: string;
  sizeBytes: number;
  folder: string;
}

export type AddPreview =
  | { status: "invalid"; fileName: string; problems: Problem[] }
  | {
      status: "new";
      token: string;
      file: FileInfo;
      pack: PackDetails;
      trackersWaiting: number;
      lookalike: string | null;
    }
  | {
      status: "update";
      token: string;
      file: FileInfo;
      installed: PackDetails;
      incoming: PackDetails;
      diff: PackDiff;
      trackerCount: number;
      versionNotNewer: boolean;
      lookalike: string | null;
    }
  | { status: "inFolder" };
