export type Vec3 = [number, number, number];
export type Prop = 'book' | 'laptop' | 'cake' | 'drum' | 'lion' | 'cup';

export interface Pose3D {
  bones?: Record<string, Vec3>;
  face?: Record<string, number>;
  gaze?: [number, number];
  offset?: Vec3;
  prop?: Prop;
  lion?: { jaw: number; blink: number; gaze?: number; sway?: number };
  sip?: number;
  holdUntil?: number;
}
