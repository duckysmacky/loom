import { queryString, request } from './client';
import type { ActivePeriodResponse } from '$lib/types/ActivePeriodResponse';
import type { AuthResponse } from '$lib/types/AuthResponse';
import type { AuthorizeDecision } from '$lib/types/AuthorizeDecision';
import type { AuthorizePreview } from '$lib/types/AuthorizePreview';
import type { AuthorizeRedirect } from '$lib/types/AuthorizeRedirect';
import type { AuthUserView } from '$lib/types/AuthUserView';
import type { CanvasArrowResponse } from '$lib/types/CanvasArrowResponse';
import type { CanvasNoteResponse } from '$lib/types/CanvasNoteResponse';
import type { CanvasResponse } from '$lib/types/CanvasResponse';
import type { ChecklistItemResponse } from '$lib/types/ChecklistItemResponse';
import type { ChangePasswordRequest } from '$lib/types/ChangePasswordRequest';
import type { DeleteAccountRequest } from '$lib/types/DeleteAccountRequest';
import type { ConnectedClientResponse } from '$lib/types/ConnectedClientResponse';
import type { CreateCanvasArrowRequest } from '$lib/types/CreateCanvasArrowRequest';
import type { CreateCanvasNoteRequest } from '$lib/types/CreateCanvasNoteRequest';
import type { CreateActivePeriodRequest } from '$lib/types/CreateActivePeriodRequest';
import type { CreatedAccessTokenResponse } from '$lib/types/CreatedAccessTokenResponse';
import type { CreateEdgeRequest } from '$lib/types/CreateEdgeRequest';
import type { CreateAccessTokenRequest } from '$lib/types/CreateAccessTokenRequest';
import type { CreateNodeRequest } from '$lib/types/CreateNodeRequest';
import type { CreatePokeRequest } from '$lib/types/CreatePokeRequest';
import type { CreateTopicRequest } from '$lib/types/CreateTopicRequest';
import type { DashboardResponse } from '$lib/types/DashboardResponse';
import type { CreatePlannerRowRequest } from '$lib/types/CreatePlannerRowRequest';
import type { CreatePlannerSectionRequest } from '$lib/types/CreatePlannerSectionRequest';
import type { CreateTaskRequest } from '$lib/types/CreateTaskRequest';
import type { DeleteTasksRequest } from '$lib/types/DeleteTasksRequest';
import type { PlannerResponse } from '$lib/types/PlannerResponse';
import type { PlannerRowResponse } from '$lib/types/PlannerRowResponse';
import type { PlannerSectionResponse } from '$lib/types/PlannerSectionResponse';
import type { TaskChange } from '$lib/types/TaskChange';
import type { TaskResponse } from '$lib/types/TaskResponse';
import type { UpdatePlannerRowRequest } from '$lib/types/UpdatePlannerRowRequest';
import type { UpdatePlannerSectionRequest } from '$lib/types/UpdatePlannerSectionRequest';
import type { UpdateTaskRequest } from '$lib/types/UpdateTaskRequest';
import type { UpdateTasksRequest } from '$lib/types/UpdateTasksRequest';
import type { EdgeResponse } from '$lib/types/EdgeResponse';
import type { OnClash } from '$lib/types/OnClash';
import type { ImportResult } from '$lib/types/ImportResult';
import type { ImportPreview } from '$lib/types/ImportPreview';
import type { ExportQuery } from '$lib/types/ExportQuery';
import type { LoginRequest } from '$lib/types/LoginRequest';
import type { McpInfoResponse } from '$lib/types/McpInfoResponse';
import type { AccessTokenResponse } from '$lib/types/AccessTokenResponse';
import type { NodeListQuery } from '$lib/types/NodeListQuery';
import type { NodeResponse } from '$lib/types/NodeResponse';
import type { PokeResponse } from '$lib/types/PokeResponse';
import type { RefreshResponse } from '$lib/types/RefreshResponse';
import type { ReorderNodesRequest } from '$lib/types/ReorderNodesRequest';
import type { Settings } from '$lib/types/Settings';
import type { SignupRequest } from '$lib/types/SignupRequest';
import type { TimelineResponse } from '$lib/types/TimelineResponse';
import type { TopicResponse } from '$lib/types/TopicResponse';
import type { UpdateActivePeriodRequest } from '$lib/types/UpdateActivePeriodRequest';
import type { UpdateCanvasNoteRequest } from '$lib/types/UpdateCanvasNoteRequest';
import type { UpdateChecklistItemRequest } from '$lib/types/UpdateChecklistItemRequest';
import type { UpdateNodeRequest } from '$lib/types/UpdateNodeRequest';
import type { UpdateTopicRequest } from '$lib/types/UpdateTopicRequest';

export const authApi = {
	signup: (body: SignupRequest) => request<AuthResponse>('POST', '/auth/signup', body),
	login: (body: LoginRequest) => request<AuthResponse>('POST', '/auth/login', body),
	logout: () => request<void>('POST', '/auth/logout'),
	me: () => request<AuthUserView>('GET', '/auth/me'),
	changePassword: (body: ChangePasswordRequest) =>
		request<RefreshResponse>('POST', '/auth/password', body),
	deleteAccount: (body: DeleteAccountRequest) => request<void>('POST', '/auth/delete-account', body)
};

export const nodesApi = {
	list: (query: NodeListQuery = {}) =>
		request<NodeResponse[]>(
			'GET',
			`/nodes${queryString({
				view: query.view,
				kind: query.kind,
				status: query.status,
				focus: query.focus
			})}`
		),
	get: (nodeId: string) => request<NodeResponse>('GET', `/nodes/${nodeId}`),
	create: (body: CreateNodeRequest) => request<NodeResponse>('POST', '/nodes', body),
	update: (nodeId: string, body: UpdateNodeRequest) =>
		request<NodeResponse>('PATCH', `/nodes/${nodeId}`, body),
	remove: (nodeId: string) => request<void>('DELETE', `/nodes/${nodeId}`),
	attachTopic: (nodeId: string, topicId: string) =>
		request<void>('POST', `/nodes/${nodeId}/topics`, { topic_id: topicId }),
	detachTopic: (nodeId: string, topicId: string) =>
		request<void>('DELETE', `/nodes/${nodeId}/topics/${topicId}`),
	poke: (nodeId: string, pokedAt?: string) =>
		request<PokeResponse>(
			'POST',
			`/nodes/${nodeId}/pokes`,
			pokedAt ? ({ poked_at: pokedAt } satisfies CreatePokeRequest) : undefined
		),
	pokes: (nodeId: string) => request<PokeResponse[]>('GET', `/nodes/${nodeId}/pokes`),
	reorder: (nodeIds: string[]) =>
		request<void>('PUT', '/nodes/order', { node_ids: nodeIds } satisfies ReorderNodesRequest),
	clearOrder: () => request<void>('DELETE', '/nodes/order')
};

export const checklistApi = {
	list: (nodeId: string) => request<ChecklistItemResponse[]>('GET', `/nodes/${nodeId}/checklist`),
	add: (nodeId: string, title: string) =>
		request<ChecklistItemResponse>('POST', `/nodes/${nodeId}/checklist`, { title }),
	update: (itemId: string, body: UpdateChecklistItemRequest) =>
		request<ChecklistItemResponse>('PATCH', `/checklist/${itemId}`, body),
	remove: (itemId: string) => request<void>('DELETE', `/checklist/${itemId}`)
};

/** Planner tasks: slices of a project or study, placed on the planner chart or not. */
export const tasksApi = {
	list: (nodeId: string) => request<TaskResponse[]>('GET', `/nodes/${nodeId}/tasks`),
	create: (nodeId: string, body: CreateTaskRequest) =>
		request<TaskResponse>('POST', `/nodes/${nodeId}/tasks`, body),
	update: (taskId: string, body: UpdateTaskRequest) =>
		request<TaskResponse>('PATCH', `/tasks/${taskId}`, body),
	remove: (taskId: string) => request<void>('DELETE', `/tasks/${taskId}`),
	/** Saves every change or, if one is rejected, none. */
	updateMany: (tasks: TaskChange[]) =>
		request<TaskResponse[]>('PATCH', '/tasks', { tasks } satisfies UpdateTasksRequest),
	/** Deletes every task or, if one is missing, none. */
	removeMany: (taskIds: string[]) =>
		request<void>('POST', '/tasks/delete', { task_ids: taskIds } satisfies DeleteTasksRequest)
};

export const plannerApi = {
	get: () => request<PlannerResponse>('GET', '/planner'),
	setNow: (nowUnit: number) =>
		request<PlannerResponse>('PUT', '/planner/now', { now_unit: nowUnit }),
	createSection: (body: CreatePlannerSectionRequest) =>
		request<PlannerSectionResponse>('POST', '/planner/sections', body),
	updateSection: (sectionId: string, body: UpdatePlannerSectionRequest) =>
		request<PlannerSectionResponse>('PATCH', `/planner/sections/${sectionId}`, body),
	removeSection: (sectionId: string) => request<void>('DELETE', `/planner/sections/${sectionId}`),
	createRow: (body: CreatePlannerRowRequest) =>
		request<PlannerRowResponse>('POST', '/planner/rows', body),
	updateRow: (rowId: string, body: UpdatePlannerRowRequest) =>
		request<PlannerRowResponse>('PATCH', `/planner/rows/${rowId}`, body),
	removeRow: (rowId: string) => request<void>('DELETE', `/planner/rows/${rowId}`)
};

export const edgesApi = {
	create: (body: CreateEdgeRequest) => request<EdgeResponse>('POST', '/edges', body),
	remove: (edgeId: string) => request<void>('DELETE', `/edges/${edgeId}`)
};

export const topicsApi = {
	list: () => request<TopicResponse[]>('GET', '/topics'),
	create: (body: CreateTopicRequest) => request<TopicResponse>('POST', '/topics', body),
	update: (topicId: string, body: UpdateTopicRequest) =>
		request<TopicResponse>('PATCH', `/topics/${topicId}`, body),
	remove: (topicId: string) => request<void>('DELETE', `/topics/${topicId}`)
};

export const periodsApi = {
	list: (nodeId: string) => request<ActivePeriodResponse[]>('GET', `/nodes/${nodeId}/periods`),
	add: (nodeId: string, body: CreateActivePeriodRequest) =>
		request<ActivePeriodResponse>('POST', `/nodes/${nodeId}/periods`, body),
	update: (periodId: string, body: UpdateActivePeriodRequest) =>
		request<ActivePeriodResponse>('PATCH', `/periods/${periodId}`, body),
	remove: (periodId: string) => request<void>('DELETE', `/periods/${periodId}`)
};

export const boardApi = {
	canvas: () => request<CanvasResponse>('GET', '/board/canvas'),
	timeline: () => request<TimelineResponse>('GET', '/board/timeline')
};

/** Sticky notes and annotation arrows on the canvas - not part of the graph. */
export const canvasApi = {
	createNote: (body: CreateCanvasNoteRequest) =>
		request<CanvasNoteResponse>('POST', '/canvas/notes', body),
	updateNote: (noteId: string, body: UpdateCanvasNoteRequest) =>
		request<CanvasNoteResponse>('PATCH', `/canvas/notes/${noteId}`, body),
	removeNote: (noteId: string) => request<void>('DELETE', `/canvas/notes/${noteId}`),
	createArrow: (body: CreateCanvasArrowRequest) =>
		request<CanvasArrowResponse>('POST', '/canvas/arrows', body),
	removeArrow: (arrowId: string) => request<void>('DELETE', `/canvas/arrows/${arrowId}`)
};

export const mcpApi = {
	info: () => request<McpInfoResponse>('GET', '/mcp/info')
};

export const tokensApi = {
	list: () => request<AccessTokenResponse[]>('GET', '/tokens'),
	create: (body: CreateAccessTokenRequest) =>
		request<CreatedAccessTokenResponse>('POST', '/tokens', body),
	remove: (tokenId: string) => request<void>('DELETE', `/tokens/${tokenId}`)
};

export const oauthApi = {
	// The consent page forwards the client's authorization request verbatim.
	preview: (search: string) => request<AuthorizePreview>('GET', `/oauth/authorize${search}`),
	decide: (body: AuthorizeDecision) => request<AuthorizeRedirect>('POST', '/oauth/authorize', body),
	clients: () => request<ConnectedClientResponse[]>('GET', '/oauth/clients'),
	revokeClient: (clientId: string) =>
		request<void>('DELETE', `/oauth/clients/${encodeURIComponent(clientId)}`)
};

// The stale list follows the account's saved settings (applied by the server).
export const dashboardApi = {
	get: () => request<DashboardResponse>('GET', '/dashboard')
};

export const settingsApi = {
	get: () => request<Settings>('GET', '/settings'),
	patch: (changes: Partial<Settings>) => request<Settings>('PATCH', '/settings', changes)
};

// A file's contents pass through as they are: only the server reads them.
export const transferApi = {
	export: (include: ExportQuery) =>
		request<unknown>(
			'GET',
			`/export?${new URLSearchParams(Object.entries(include).map(([part, on]) => [part, String(on)]))}`
		),
	preview: (file: unknown) => request<ImportPreview>('POST', '/import/preview', file),
	import: (file: unknown, onClash?: OnClash) =>
		request<ImportResult>('POST', `/import${queryString({ on_clash: onClash })}`, file)
};
