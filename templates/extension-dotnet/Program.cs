// The program of the extension `acme.pricer-dotnet`. The desk starts it once its user signs in, with
// the address of its bridge in QORDIA_BRIDGE_URL and a secret to join it with once in
// QORDIA_BRIDGE_SECRET, and stops it as they sign out. It prices each instrument raised with the
// intent GetPrice. The messages are FDC3's, as https://qordia.app/docs/bridge describes.
using System.Net.WebSockets;
using System.Text;
using System.Text.Json.Nodes;

var url = Environment.GetEnvironmentVariable("QORDIA_BRIDGE_URL");
var secret = Environment.GetEnvironmentVariable("QORDIA_BRIDGE_SECRET");
if (url is null || secret is null)
{
    Console.Error.WriteLine("pricer: the desk starts it, with QORDIA_BRIDGE_URL and QORDIA_BRIDGE_SECRET");
    return 1;
}

using var socket = new ClientWebSocket();
var buffer = new byte[64 * 1024];
using var text = new MemoryStream();
try
{
    await socket.ConnectAsync(new Uri(url), CancellationToken.None);
    await Send(new JsonObject
    {
        ["type"] = "WSCPApplicationConnect",
        ["meta"] = new JsonObject { ["timestamp"] = Now(), ["connectionAttemptUuid"] = Guid.NewGuid().ToString() },
        ["payload"] = new JsonObject { ["protocolVersion"] = "1.0", ["sharedSecret"] = secret },
    });
    var welcome = await Receive();
    if (welcome?["type"]?.GetValue<string>() != "WSCPDesktopAgentConnect")
    {
        Console.Error.WriteLine($"pricer: the desk refused it: {welcome?["payload"]?["message"]}");
        return 1;
    }
    await Send(Request("addIntentListenerRequest", new JsonObject { ["intent"] = "GetPrice" }));
    // It never joins again by itself: the desk starts it again if it should run.
    while (await Receive() is { } message)
    {
        if (message["type"]?.GetValue<string>() == "intentEvent")
        {
            await Send(Request("intentResultRequest", new JsonObject
            {
                ["intentEventUuid"] = message["meta"]?["eventUuid"]?.DeepClone(),
                ["raiseIntentRequestUuid"] = message["payload"]?["raiseIntentRequestUuid"]?.DeepClone(),
                ["intentResult"] = new JsonObject { ["context"] = Price(message["payload"]?["context"]) },
            }));
        }
    }
    return 0;
}
catch (WebSocketException error)
{
    Console.Error.WriteLine($"pricer: {error.Message}");
    return 1;
}

static JsonObject Price(JsonNode? instrument) => new()
{
    ["type"] = "acme.price",
    ["id"] = instrument?["id"]?.DeepClone() ?? new JsonObject(),
    ["value"] = 412,
};

static JsonObject Request(string kind, JsonObject payload) => new()
{
    ["type"] = kind,
    ["meta"] = new JsonObject { ["requestUuid"] = Guid.NewGuid().ToString(), ["timestamp"] = Now() },
    ["payload"] = payload,
};

static string Now() => DateTime.UtcNow.ToString("O");

Task Send(JsonObject message) => socket.SendAsync(
    Encoding.UTF8.GetBytes(message.ToJsonString()), WebSocketMessageType.Text, true, CancellationToken.None);

// The next message from the desk, or null once it closed the connection.
async Task<JsonNode?> Receive()
{
    text.SetLength(0);
    while (true)
    {
        var part = await socket.ReceiveAsync(buffer, CancellationToken.None);
        if (part.MessageType == WebSocketMessageType.Close)
        {
            return null;
        }
        text.Write(buffer, 0, part.Count);
        if (part.EndOfMessage)
        {
            return JsonNode.Parse(text.GetBuffer().AsSpan(0, (int)text.Length));
        }
    }
}
