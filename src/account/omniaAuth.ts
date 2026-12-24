import { omniaRequest, type OmniaUser } from "./omniaApi";

type AuthResponse = {
  token: string;
  user: OmniaUser;
};

type RegisterResponse = {
  message: string;
  user: OmniaUser;
};

let authToken: string | null = null;
let currentUser: OmniaUser | null = null;

export async function register(
  nickname: string,
  email: string,
  password: string
): Promise<RegisterResponse> {
  return omniaRequest<RegisterResponse>("/api/auth/register", {
    method: "POST",
    body: JSON.stringify({ nickname, email, password }),
  });
}

export async function login(
  loginValue: string,
  password: string
): Promise<OmniaUser> {
  const response = await omniaRequest<AuthResponse>("/api/auth/login", {
    method: "POST",
    body: JSON.stringify({
      login: loginValue,
      password,
    }),
  });

  authToken = response.token;
  currentUser = response.user;

  return response.user;
}

export function logout() {
  authToken = null;
  currentUser = null;
}

export function getCurrentUser() {
  return currentUser;
}

export function getAuthToken() {
  return authToken;
}