-- Planner: tasks (slices of a project/study laid out on a unit-based gantt
-- chart), the rows they sit in and the optional sections grouping rows.
-- Tasks inherit ownership from their node, like checklist items.
CREATE TYPE task_status AS ENUM ('not_started', 'in_progress', 'completed');

CREATE TABLE planner_sections (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title text NOT NULL CHECK (title <> ''),
    position integer NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_planner_sections_user ON planner_sections (user_id, position);

-- Deleting a section moves its rows to root level.
CREATE TABLE planner_rows (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    section_id uuid REFERENCES planner_sections(id) ON DELETE SET NULL,
    title text NOT NULL CHECK (title <> ''),
    position integer NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_planner_rows_user ON planner_rows (user_id, position);

-- A task is placed (row + start) or unplaced (neither). Deleting a row
-- unplaces its tasks first (repo::planner::delete_row), so the FK stays plain.
CREATE TABLE tasks (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    node_id uuid NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    row_id uuid REFERENCES planner_rows(id),
    title text NOT NULL,
    description text NOT NULL DEFAULT '',
    color text,
    status task_status NOT NULL DEFAULT 'not_started',
    start_unit integer CHECK (start_unit IS NULL OR start_unit >= 0),
    duration integer NOT NULL DEFAULT 1 CHECK (duration > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT tasks_placed_has_start CHECK ((row_id IS NULL) = (start_unit IS NULL))
);

CREATE INDEX idx_tasks_node ON tasks (node_id);
CREATE INDEX idx_tasks_row ON tasks (row_id, start_unit);

-- The "Now line": the planner unit currently being worked in.
ALTER TABLE users
    ADD COLUMN planner_now_unit integer NOT NULL DEFAULT 0 CHECK (planner_now_unit >= 0);
