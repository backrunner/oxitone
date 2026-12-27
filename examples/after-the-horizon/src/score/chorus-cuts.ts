import { cut, type Cut } from "./cuts.js";

const halfTurn = [
  cut("piston", 2.5, 0.2, "oww"),
  cut("piston", 2.75, 0.2, "eee"),
  cut("maw", 3, 0.46, "yoi"),
  cut("razor", 3.5, 0.46, "yah", { key: 12, bend: "scoop" }),
];
const growlTurn = [cut("maw", 2.5, 0.7, "yoi"), cut("maw", 3.25, 0.7, "wow", { pulses: 2 })];
const sawTurn = [cut("chainsaw", 2.5, 0.95, "wow", { pulses: 2 }), cut("maw", 3.5, 0.46, "yah")];
const fullTurn = [
  cut("chainsaw", 2.5, 0.46, "wow"),
  cut("maw", 3, 0.46, "yoi"),
  cut("maw", 3.5, 0.44, "yah", { bend: "dive" }),
];

/** The chords stop on the backbeat of every second bar and the rack answers the hook until the bar line. */
export const chorusCuts = (pos: number): readonly Cut[] =>
  [[], growlTurn, [], halfTurn, [], sawTurn, [], fullTurn][pos]!;
