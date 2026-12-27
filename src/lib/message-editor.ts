export interface MessageToEdit {
	readonly title: string;
	readonly message: string;
}

/** Null when the user gave up on the message. */
export type OpenMessageEditor = (
	toEdit: MessageToEdit,
) => Promise<string | null>;
