export const pendingRead = (reviewId: string) => ({
	reviewId,
	readState: "pending",
	threads: [],
	diffThreads: [],
});

export const readyRead = (reviewId: string, threadId: string) => ({
	reviewId,
	readState: "ready",
	threads: [threadId],
	diffThreads: [threadId],
});
