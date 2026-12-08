import { useState, type FormEvent } from "react";
import { useNavigate } from "react-router-dom";
import { useAuth } from "../auth";
import { Button, Card, Input } from "../components/ui";
import { ErrorMsg, Field } from "../ui";

export function Signup() {
  const { signup } = useAuth();
  const go = useNavigate();
  const [handle, setHandle] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<unknown>();
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (password.length < 10) { setError("Password needs at least 10 characters."); return; }
    try { await signup(handle, email, password); go("/dashboard"); } catch (err) { setError(err); }
  };
  return (
    <section className="mx-auto mt-8 max-w-sm">
      <Card>
      <h1 className="mb-5 text-xl font-semibold tracking-tight">Sign up</h1>
      <form onSubmit={submit}>
        <Field label="Handle (your namespace)"><Input value={handle} onChange={(e) => setHandle(e.target.value)} required /></Field>
        <Field label="Email"><Input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required /></Field>
        <Field label="Password (10 characters or more)"><Input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required /></Field>
        <ErrorMsg error={error} />
        <Button type="submit" className="w-full">Create account</Button>
      </form>
      </Card>
    </section>
  );
}
