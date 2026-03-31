import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, act } from "@testing-library/react";
import { AuthProvider, useAuth } from "@/lib/auth";

// Helper component to access auth context
function AuthConsumer() {
  const { user, loading } = useAuth();
  if (loading) return <div>Loading</div>;
  if (user) return <div>Logged in as {user.name}</div>;
  return <div>Not logged in</div>;
}

describe("AuthProvider", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    localStorage.clear();
  });

  it("starts with no user when no token stored", async () => {
    global.fetch = vi.fn();

    await act(async () => {
      render(
        <AuthProvider>
          <AuthConsumer />
        </AuthProvider>
      );
    });

    expect(screen.getByText("Not logged in")).toBeTruthy();
    expect(fetch).not.toHaveBeenCalled();
  });

  it("fetches user when token exists in localStorage", async () => {
    localStorage.setItem("token", "stored-token");
    global.fetch = vi.fn().mockResolvedValue({
      ok: true,
      json: () =>
        Promise.resolve({
          id: "1",
          email: "test@test.com",
          name: "Test User",
          email_verified: true,
        }),
    });

    await act(async () => {
      render(
        <AuthProvider>
          <AuthConsumer />
        </AuthProvider>
      );
    });

    expect(screen.getByText("Logged in as Test User")).toBeTruthy();
  });

  it("clears token on failed /me fetch", async () => {
    localStorage.setItem("token", "expired-token");
    global.fetch = vi.fn().mockResolvedValue({
      ok: false,
      status: 401,
      statusText: "Unauthorized",
      json: () => Promise.resolve({ error: "Unauthorized" }),
    });

    await act(async () => {
      render(
        <AuthProvider>
          <AuthConsumer />
        </AuthProvider>
      );
    });

    expect(screen.getByText("Not logged in")).toBeTruthy();
    expect(localStorage.getItem("token")).toBeNull();
  });
});
