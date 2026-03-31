"use client";

import { FormEvent, useCallback, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { useAuth } from "@/lib/auth";
import { api } from "@/lib/api";
import { useWebSocket } from "@/lib/useWebSocket";

interface Item {
  id: string;
  title: string;
  description: string;
  completed: boolean;
  created_at: string;
}

interface PaginatedResponse {
  data: Item[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export default function ItemsPage() {
  const { user, loading: authLoading, logout } = useAuth();
  const router = useRouter();
  const [items, setItems] = useState<Item[]>([]);
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [error, setError] = useState("");
  const [page, setPage] = useState(1);
  const [totalPages, setTotalPages] = useState(1);
  const [total, setTotal] = useState(0);

  // Search & filter state
  const [search, setSearch] = useState("");
  const [filterCompleted, setFilterCompleted] = useState<string>("");
  const [sort, setSort] = useState("-created_at");
  const searchTimeout = useRef<ReturnType<typeof setTimeout> | null>(null);

  const buildQuery = useCallback(
    (p: number) => {
      const params = new URLSearchParams();
      params.set("page", String(p));
      params.set("per_page", "10");
      params.set("sort", sort);
      if (search.trim()) params.set("q", search.trim());
      if (filterCompleted) params.set("completed", filterCompleted);
      return params.toString();
    },
    [search, filterCompleted, sort]
  );

  const fetchItems = useCallback(
    async (p: number = 1) => {
      try {
        const data = await api<PaginatedResponse>(`/items?${buildQuery(p)}`);
        setItems(data.data);
        setPage(data.page);
        setTotalPages(data.total_pages);
        setTotal(data.total);
      } catch {
        setError("Failed to load items");
      }
    },
    [buildQuery]
  );

  // Live updates via WebSocket
  useWebSocket(
    useCallback(() => {
      fetchItems(page);
    }, [fetchItems, page])
  );

  useEffect(() => {
    if (!authLoading && !user) {
      router.push("/login");
      return;
    }
    if (user) fetchItems(1);
  }, [user, authLoading, router, fetchItems]);

  // Debounced search
  function handleSearchChange(value: string) {
    setSearch(value);
    if (searchTimeout.current) {
      clearTimeout(searchTimeout.current);
    }
    searchTimeout.current = setTimeout(() => fetchItems(1), 300);
  }

  async function handleCreate(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      await api("/items", {
        method: "POST",
        body: JSON.stringify({ title, description: description || undefined }),
      });
      setTitle("");
      setDescription("");
      fetchItems(1);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : "Failed to create item");
    }
  }

  async function toggleComplete(item: Item) {
    await api(`/items/${item.id}`, {
      method: "PUT",
      body: JSON.stringify({ completed: !item.completed }),
    });
    fetchItems(page);
  }

  async function deleteItem(id: string) {
    await api(`/items/${id}`, { method: "DELETE" });
    fetchItems(page);
  }

  async function handleFileUpload(itemId: string, file: File) {
    const formData = new FormData();
    formData.append("file", file);
    formData.append("item_id", itemId);

    try {
      await fetch(
        `${process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8080/api"}/uploads`,
        {
          method: "POST",
          headers: {
            Authorization: `Bearer ${localStorage.getItem("token")}`,
          },
          body: formData,
        }
      );
    } catch {
      setError("Upload failed");
    }
  }

  if (authLoading) {
    return (
      <main className="flex h-screen items-center justify-center">
        <p className="text-gray-500">Loading...</p>
      </main>
    );
  }
  if (!user) return null;

  return (
    <main className="mx-auto max-w-2xl px-4 py-8">
      {/* Email verification banner */}
      {!user.email_verified && (
        <div className="mb-4 rounded-lg border border-yellow-300 bg-yellow-50 px-4 py-3 text-sm text-yellow-800">
          Please verify your email address. Check your inbox for a verification link.
        </div>
      )}

      {/* Header */}
      <header className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold">My Items</h1>
          <p className="text-sm text-gray-500">
            {total} item{total !== 1 && "s"} total
            <span
              className="ml-2 inline-block h-2 w-2 rounded-full bg-green-400"
              title="Live updates active"
            />
          </p>
        </div>
        <div className="flex items-center gap-3">
          <span className="text-sm text-gray-600">{user.name}</span>
          <button
            onClick={logout}
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-sm hover:bg-gray-100"
          >
            Logout
          </button>
        </div>
      </header>

      {/* Search & Filter bar */}
      <div className="mt-4 flex flex-wrap gap-2">
        <input
          placeholder="Search items..."
          value={search}
          onChange={(e) => handleSearchChange(e.target.value)}
          className="flex-1 min-w-[200px] rounded-lg border border-gray-300 px-3 py-2 text-sm focus:border-blue-500 focus:ring-2 focus:ring-blue-200 focus:outline-none"
        />
        <select
          value={filterCompleted}
          onChange={(e) => {
            setFilterCompleted(e.target.value);
            setTimeout(() => fetchItems(1), 0);
          }}
          className="rounded-lg border border-gray-300 px-3 py-2 text-sm"
        >
          <option value="">All</option>
          <option value="false">Active</option>
          <option value="true">Completed</option>
        </select>
        <select
          value={sort}
          onChange={(e) => {
            setSort(e.target.value);
            setTimeout(() => fetchItems(1), 0);
          }}
          className="rounded-lg border border-gray-300 px-3 py-2 text-sm"
        >
          <option value="-created_at">Newest</option>
          <option value="created_at">Oldest</option>
          <option value="title">Title A-Z</option>
          <option value="-title">Title Z-A</option>
          <option value="-updated_at">Recently updated</option>
        </select>
      </div>

      {/* Create form */}
      <form onSubmit={handleCreate} className="mt-4 flex gap-2">
        <input
          placeholder="Title"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          required
          className="flex-[2] rounded-lg border border-gray-300 px-3 py-2 text-sm focus:border-blue-500 focus:ring-2 focus:ring-blue-200 focus:outline-none"
        />
        <input
          placeholder="Description (optional)"
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          className="flex-[3] rounded-lg border border-gray-300 px-3 py-2 text-sm focus:border-blue-500 focus:ring-2 focus:ring-blue-200 focus:outline-none"
        />
        <button
          type="submit"
          className="rounded-lg bg-gray-900 px-4 py-2 text-sm font-medium text-white hover:bg-gray-800"
        >
          Add
        </button>
      </form>

      {error && <p className="mt-3 text-sm text-red-600">{error}</p>}

      {/* Items list */}
      {items.length === 0 ? (
        <p className="mt-8 text-center text-gray-400">
          {search ? "No items match your search." : "No items yet. Create one above."}
        </p>
      ) : (
        <ul className="mt-6 divide-y divide-gray-200 rounded-lg border border-gray-200">
          {items.map((item) => (
            <li key={item.id} className="flex items-center gap-3 px-4 py-3">
              <input
                type="checkbox"
                checked={item.completed}
                onChange={() => toggleComplete(item)}
                className="h-4 w-4 rounded border-gray-300"
              />
              <div
                className={`flex-1 ${item.completed ? "text-gray-400 line-through" : ""}`}
              >
                <p className="font-medium">{item.title}</p>
                {item.description && (
                  <p className="mt-0.5 text-sm text-gray-500">
                    {item.description}
                  </p>
                )}
              </div>
              <label className="cursor-pointer text-sm text-blue-500 hover:text-blue-700">
                Attach
                <input
                  type="file"
                  className="hidden"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file) handleFileUpload(item.id, file);
                  }}
                />
              </label>
              <button
                onClick={() => deleteItem(item.id)}
                className="text-sm text-red-500 hover:text-red-700"
              >
                Delete
              </button>
            </li>
          ))}
        </ul>
      )}

      {/* Pagination */}
      {totalPages > 1 && (
        <div className="mt-4 flex items-center justify-center gap-2">
          <button
            onClick={() => fetchItems(page - 1)}
            disabled={page <= 1}
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-sm hover:bg-gray-100 disabled:opacity-40"
          >
            Previous
          </button>
          <span className="text-sm text-gray-600">
            Page {page} of {totalPages}
          </span>
          <button
            onClick={() => fetchItems(page + 1)}
            disabled={page >= totalPages}
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-sm hover:bg-gray-100 disabled:opacity-40"
          >
            Next
          </button>
        </div>
      )}
    </main>
  );
}
