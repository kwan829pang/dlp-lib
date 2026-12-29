using System.Net.Http.Json;
using System.Text.Json.Serialization;

const string Payload = "secret log line\nuser=alice";
var baseUrl = Environment.GetEnvironmentVariable("DLP_API") ?? "http://127.0.0.1:8787";

using var http = new HttpClient { BaseAddress = new Uri(baseUrl) };

var health = await http.GetAsync("/health");
if (!health.IsSuccessStatusCode)
{
    Console.Error.WriteLine("server is not healthy");
    return 1;
}

var cipher = await PostAsync(http, "/v1/obfuscate", Payload);
if (cipher is null || !cipher.Contains('\n'))
{
    Console.Error.WriteLine("obfuscate failed");
    return 1;
}

var plain = await PostAsync(http, "/v1/deobfuscate", cipher);
if (plain != Payload)
{
    Console.Error.WriteLine("round-trip mismatch");
    return 1;
}

Console.WriteLine("round-trip ok");
return 0;

static async Task<string?> PostAsync(HttpClient http, string path, string payload)
{
    using var response = await http.PostAsJsonAsync(path, new PayloadBody(payload));
    var body = await response.Content.ReadFromJsonAsync<ResultBody>();
    if (!response.IsSuccessStatusCode || body is null)
    {
        Console.Error.WriteLine(body?.Error ?? "request failed");
        return null;
    }
    return body.Result;
}

internal sealed record PayloadBody([property: JsonPropertyName("payload")] string Payload);

internal sealed class ResultBody
{
    [JsonPropertyName("result")]
    public string? Result { get; set; }

    [JsonPropertyName("error")]
    public string? Error { get; set; }
}
