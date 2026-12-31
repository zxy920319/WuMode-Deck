export type Request = {
  id: number;
  session?: number;
  at: number;
  offset: number;
  toggle?: number;
  cancel: boolean;
};
export type BatchPage = {
  session: number;
  at: number;
  parent: number;
  path: string;
  offset: number;
  total: number;
  count: number;
  bytes: number;
  rows: {
    id: number;
    name: string;
    kind: string;
    reason: string;
    partial: boolean;
    bytes: number;
    selected: boolean;
    some: boolean;
    folder: boolean;
  }[];
};
