const API_URL = "https://omnia-api-y8og.onrender.com";

export type OmniaUser = {
  id: number;
  nickname: string;
  email: string;
};

export async function omniaRequest<T>(
  endpoint: string,
  options: RequestInit = {}
): Promise<T> {
  const response = await fetch(`${API_URL}${endpoint}`, {
    ...options,
    headers: {
      "Content-Type": "application/json",
      ...options.headers,
    },
  });

  const data = await response.json();

  if (!response.ok) {
    throw new Error(data.error || "Ошибка соединения с сервером");
  }

  return data as T;
}