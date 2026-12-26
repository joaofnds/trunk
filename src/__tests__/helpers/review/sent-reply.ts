export function sentReply(text: string) {
	return { path: "/repo", threadId: "c1", text, delivery: "send" };
}

export function heldReply(text: string) {
	return { path: "/repo", threadId: "c1", text, delivery: "hold" };
}
