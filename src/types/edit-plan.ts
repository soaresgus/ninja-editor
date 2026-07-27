export interface EditPlan {
  version: string;
  source_video: string;
  output_name: string;
  settings: { resolution: string; fps: number };
  actions: unknown[];
};
