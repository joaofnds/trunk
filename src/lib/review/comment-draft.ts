import type { Delivery } from "../command-arguments.js";

export type CommentAction = Delivery | "cancel";

export interface CommentDraft {
	readonly text: string;
	readonly busy: CommentAction | null;
	readonly savable: boolean;
	readonly write: (text: string) => void;
}
